//! AVIF output: frames encoded as AV1 with rav1e, in an AVIF file holding
//! one image, or an image sequence that loops.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;

use rav1e::prelude::{
    ChromaSampling, ColorDescription, ColorPrimaries, Config, Context, EncoderConfig,
    EncoderStatus, Frame, FrameType, MatrixCoefficients, PixelRange, Rational,
    TransferCharacteristics,
};

use crate::error::{Error, Result};

/// The encoder's speed, from 0 to 10. The fastest leaves ghosts of edges
/// and text in the frames after the first.
const SPEED: u8 = 9;
/// The quantizer, from 0 to 255: lower keeps more detail, in larger files.
const QUANTIZER: usize = 140;
/// How many tiles each frame is cut into, encoded in parallel. A fixed
/// number keeps the output the same on every machine.
const TILES: usize = 8;
/// Ticks per second of the clock frames are timed by.
const TIMESCALE: u32 = 1000;

/// The colors frames are encoded in: sRGB, converted to YUV with the BT.601
/// matrix, in full range.
const COLOR: ColorDescription = ColorDescription {
    color_primaries: ColorPrimaries::BT709,
    transfer_characteristics: TransferCharacteristics::SRGB,
    matrix_coefficients: MatrixCoefficients::BT601,
};

/// The frame `k` of an animation, as non-premultiplied RGBA pixels.
pub(crate) type RenderFrame<'a> = dyn Fn(usize) -> Result<Vec<u8>> + Sync + 'a;

/// Encode `frames` frames of `width` by `height` pixels, each shown for
/// `seconds_per_frame`, as AVIF: a still image for one frame, else an image
/// sequence that loops forever. Transparent pixels are blended over white,
/// as the file has no alpha.
///
/// Frames are rendered and converted to YUV on threads of their own, ahead
/// of the encoder, which takes them in order.
pub(crate) fn encode(
    width: u32,
    height: u32,
    frames: usize,
    seconds_per_frame: f64,
    render: &RenderFrame,
) -> Result<Vec<u8>> {
    let frames = frames.max(1);
    let still = frames == 1;
    let (width_px, height_px) = (width as usize, height as usize);
    let mut context = encoder(width, height, frames, still)?;
    let workers = thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(frames);
    let mut samples = Vec::with_capacity(frames);
    let next = AtomicUsize::new(0);
    thread::scope(|scope| -> Result<()> {
        // NOTE: Bounded, so that rendering keeps only a few frames ahead
        let (sender, receiver) = mpsc::sync_channel(workers);
        for _ in 0..workers {
            let (next, sender) = (&next, sender.clone());
            scope.spawn(move || loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= frames {
                    break;
                }
                let planes = render(k).map(|rgba| Planes::of(&rgba, width_px, height_px));
                // NOTE: The encoder stops taking frames on an error
                if sender.send((k, planes)).is_err() {
                    break;
                }
            });
        }
        drop(sender);
        let mut early = BTreeMap::new();
        let mut expected = 0;
        for (k, planes) in receiver {
            early.insert(k, planes);
            while let Some(planes) = early.remove(&expected) {
                context
                    .send_frame(planes?.frame(&context))
                    .map_err(encode_error)?;
                receive(&mut context, &mut samples)?;
                expected += 1;
            }
        }
        Ok(())
    })?;
    context.flush();
    receive(&mut context, &mut samples)?;
    if samples.len() != frames {
        return Err(Error::Render(format!(
            "the AV1 encoder gave {} frames of {frames}",
            samples.len()
        )));
    }
    let ticks = (seconds_per_frame * TIMESCALE as f64).round().max(1.0) as u32;
    Ok(container(
        width,
        height,
        &context.container_sequence_header(),
        &samples,
        ticks,
    ))
}

fn encode_error(err: impl std::fmt::Display) -> Error {
    Error::Render(format!("AV1 encoding failed: {err}"))
}

fn encoder(width: u32, height: u32, frames: usize, still: bool) -> Result<Context<u8>> {
    let mut config = EncoderConfig::with_speed_preset(SPEED);
    config.width = width as usize;
    config.height = height as usize;
    config.chroma_sampling = ChromaSampling::Cs420;
    config.pixel_range = PixelRange::Full;
    config.color_description = Some(COLOR);
    config.quantizer = QUANTIZER;
    config.tiles = TILES;
    config.still_picture = still;
    // NOTE: A key frame only at the start: the turn changes every frame a
    // little, which the frames after it encode cheaply
    config.min_key_frame_interval = 0;
    config.max_key_frame_interval = frames as u64;
    config.time_base = Rational::new(1, TIMESCALE as u64);
    Config::new()
        .with_encoder_config(config)
        .new_context()
        .map_err(encode_error)
}

/// A frame of the AV1 stream: the OBUs of one temporal unit.
struct Sample {
    data: Vec<u8>,
    key: bool,
}

/// Take the frames the encoder has ready.
fn receive(context: &mut Context<u8>, samples: &mut Vec<Sample>) -> Result<()> {
    loop {
        match context.receive_packet() {
            Ok(packet) => samples.push(Sample {
                data: without_temporal_delimiters(&packet.data)?,
                key: packet.frame_type == FrameType::KEY,
            }),
            Err(EncoderStatus::Encoded) => {}
            Err(EncoderStatus::NeedMoreData | EncoderStatus::LimitReached) => return Ok(()),
            Err(err) => return Err(encode_error(err)),
        }
    }
}

/// The OBUs of `data`, but for temporal delimiters, which a frame of an
/// AVIF file must not hold.
fn without_temporal_delimiters(data: &[u8]) -> Result<Vec<u8>> {
    const TEMPORAL_DELIMITER: u8 = 2;
    let malformed = || Error::Render("the AV1 encoder gave a malformed frame".to_string());
    let mut out = Vec::with_capacity(data.len());
    let mut rest = data;
    while let Some(&header) = rest.first() {
        let kind = (header >> 3) & 0xf;
        let extended = header & 0x4 != 0;
        if header & 0x2 == 0 {
            // NOTE: An OBU without its size runs to the end of the data
            if kind != TEMPORAL_DELIMITER {
                out.extend_from_slice(rest);
            }
            break;
        }
        let mut at = 1 + usize::from(extended);
        let mut size = 0usize;
        for shift in (0..8).map(|i| 7 * i) {
            let byte = *rest.get(at).ok_or_else(malformed)?;
            at += 1;
            size |= usize::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                break;
            }
        }
        let end = at.checked_add(size).filter(|&end| end <= rest.len());
        let end = end.ok_or_else(malformed)?;
        if kind != TEMPORAL_DELIMITER {
            out.extend_from_slice(&rest[..end]);
        }
        rest = &rest[end..];
    }
    Ok(out)
}

/// A frame in the colors of [`COLOR`], with chroma at half the resolution.
struct Planes {
    width: usize,
    luma: Vec<u8>,
    blue: Vec<u8>,
    red: Vec<u8>,
}

impl Planes {
    /// The planes of `rgba` pixels, with chroma averaged over the pixels it
    /// covers.
    fn of(rgba: &[u8], width: usize, height: usize) -> Self {
        let (chroma_width, chroma_height) = (width.div_ceil(2), height.div_ceil(2));
        let mut luma = vec![0u8; width * height];
        let mut sums = vec![[0f32; 3]; chroma_width * chroma_height];
        let (pixels, _) = rgba.as_chunks::<4>();
        for (i, &[r, g, b, a]) in pixels.iter().enumerate() {
            let alpha = a as f32 / 255.0;
            let [r, g, b] = [r, g, b].map(|c| c as f32 * alpha + 255.0 * (1.0 - alpha));
            luma[i] = (0.299 * r + 0.587 * g + 0.114 * b).round() as u8;
            let sum = &mut sums[(i / width / 2) * chroma_width + (i % width) / 2];
            sum[0] += -0.168_736 * r - 0.331_264 * g + 0.5 * b;
            sum[1] += 0.5 * r - 0.418_688 * g - 0.081_312 * b;
            sum[2] += 1.0;
        }
        let chroma = |k: usize| -> Vec<u8> {
            sums.iter()
                .map(|sum| (sum[k] / sum[2] + 128.0).round().clamp(0.0, 255.0) as u8)
                .collect()
        };
        Self {
            width,
            luma,
            blue: chroma(0),
            red: chroma(1),
        }
    }

    /// The frame of the encoder of `context`.
    fn frame(&self, context: &Context<u8>) -> Frame<u8> {
        let mut frame = context.new_frame();
        frame.planes[0].copy_from_raw_u8(&self.luma, self.width, 1);
        frame.planes[1].copy_from_raw_u8(&self.blue, self.width.div_ceil(2), 1);
        frame.planes[2].copy_from_raw_u8(&self.red, self.width.div_ceil(2), 1);
        frame
    }
}

/// A box of the ISO base media file format, which AVIF files are made of.
fn bmff_box(kind: &[u8; 4], parts: &[&[u8]]) -> Vec<u8> {
    let size: usize = 8 + parts.iter().map(|p| p.len()).sum::<usize>();
    let mut out = Vec::with_capacity(size);
    out.extend_from_slice(&(size as u32).to_be_bytes());
    out.extend_from_slice(kind);
    for part in parts {
        out.extend_from_slice(part);
    }
    out
}

/// A box with a version and flags.
fn full_box(kind: &[u8; 4], version: u8, flags: u32, parts: &[&[u8]]) -> Vec<u8> {
    let head = ((u32::from(version) << 24) | flags).to_be_bytes();
    let mut all: Vec<&[u8]> = vec![&head];
    all.extend_from_slice(parts);
    bmff_box(kind, &all)
}

/// Big-endian bytes of 32-bit numbers.
fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_be_bytes()).collect()
}

/// The transform of a track or movie: none.
const IDENTITY: [u32; 9] = [0x0001_0000, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000];

/// A duration that the file does not end, written by a track repeated forever.
const INDEFINITE: u32 = u32::MAX;

/// The AVIF file of `samples`, each shown for `ticks` of [`TIMESCALE`]:
/// the first is its image, and more make a sequence that loops.
fn container(width: u32, height: u32, av1c: &[u8], samples: &[Sample], ticks: u32) -> Vec<u8> {
    let animated = samples.len() > 1;
    // NOTE: The boxes before the data say where it starts, which changes
    // none of their sizes
    let head = |data_start: u32| -> Vec<u8> {
        let mut out = file_type(animated);
        out.extend(meta(
            width,
            height,
            av1c,
            data_start,
            samples[0].data.len() as u32,
        ));
        if animated {
            out.extend(movie(width, height, av1c, samples, ticks, data_start));
        }
        out
    };
    let data_start = (head(0).len() + 8) as u32;
    let mut out = head(data_start);
    let data: Vec<&[u8]> = samples.iter().map(|s| s.data.as_slice()).collect();
    out.extend(bmff_box(b"mdat", &data));
    out
}

fn file_type(animated: bool) -> Vec<u8> {
    let brands: &[&[u8; 4]] = if animated {
        &[
            b"avis", b"avif", b"msf1", b"iso8", b"mif1", b"miaf", b"MA1B",
        ]
    } else {
        &[b"avif", b"mif1", b"miaf", b"MA1B"]
    };
    let mut parts: Vec<&[u8]> = vec![brands[0], &[0; 4]];
    parts.extend(brands.iter().map(|b| b.as_slice()));
    bmff_box(b"ftyp", &parts)
}

/// The colors of [`COLOR`], as a box.
fn colour(full_range: bool) -> Vec<u8> {
    let mut nclx = b"nclx".to_vec();
    for code in [
        COLOR.color_primaries as u16,
        COLOR.transfer_characteristics as u16,
        COLOR.matrix_coefficients as u16,
    ] {
        nclx.extend_from_slice(&code.to_be_bytes());
    }
    nclx.push(if full_range { 0x80 } else { 0 });
    bmff_box(b"colr", &[&nclx])
}

/// The handler of pictures, for an image or a track of them.
fn picture_handler() -> Vec<u8> {
    full_box(b"hdlr", 0, 0, &[&[0; 4], b"pict", &[0; 12], &[0]])
}

/// The image of the file: the first frame, `length` bytes from `data_start`.
fn meta(width: u32, height: u32, av1c: &[u8], data_start: u32, length: u32) -> Vec<u8> {
    const ITEM: [u8; 2] = 1u16.to_be_bytes();
    let primary = full_box(b"pitm", 0, 0, &[&ITEM]);
    // NOTE: Offsets and lengths of 4 bytes, no base offset, and one item of
    // one extent in this file
    let location = full_box(
        b"iloc",
        0,
        0,
        &[
            &[0x44, 0],
            &1u16.to_be_bytes(),
            &ITEM,
            &[0; 2],
            &1u16.to_be_bytes(),
            &words(&[data_start, length]),
        ],
    );
    let entry = full_box(b"infe", 2, 0, &[&ITEM, &[0; 2], b"av01", &[0]]);
    let info = full_box(b"iinf", 0, 0, &[&1u16.to_be_bytes(), &entry]);
    let properties = bmff_box(
        b"ipco",
        &[
            &full_box(b"ispe", 0, 0, &[&words(&[width, height])]),
            &full_box(b"pixi", 0, 0, &[&[3, 8, 8, 8]]),
            &bmff_box(b"av1C", &[av1c]),
            &colour(true),
        ],
    );
    // NOTE: The properties by their place, from 1; the decoder must know
    // the AV1 configuration, which is marked essential
    let association = full_box(b"ipma", 0, 0, &[&words(&[1]), &ITEM, &[4, 1, 2, 0x83, 4]]);
    let item_properties = bmff_box(b"iprp", &[&properties, &association]);
    full_box(
        b"meta",
        0,
        0,
        &[
            &picture_handler(),
            &primary,
            &location,
            &info,
            &item_properties,
        ],
    )
}

/// The image sequence: a track of `samples`, stored one after another from
/// `data_start`, repeated forever.
fn movie(
    width: u32,
    height: u32,
    av1c: &[u8],
    samples: &[Sample],
    ticks: u32,
    data_start: u32,
) -> Vec<u8> {
    let count = samples.len() as u32;
    let duration = count * ticks;
    let header = full_box(
        b"mvhd",
        0,
        0,
        &[
            &words(&[0, 0, TIMESCALE, INDEFINITE, 0x0001_0000]),
            &[0x01, 0x00, 0, 0],
            &words(&[0, 0]),
            &words(&IDENTITY),
            &words(&[0; 6]),
            &words(&[2]),
        ],
    );
    // NOTE: Flags: the track is enabled and in the movie
    let track_header = full_box(
        b"tkhd",
        0,
        0x3,
        &[
            &words(&[0, 0, 1, 0, INDEFINITE, 0, 0]),
            &[0; 8],
            &words(&IDENTITY),
            &words(&[width << 16, height << 16]),
        ],
    );
    // NOTE: An edit of the whole track, with the flag that repeats it
    let edit_list = full_box(b"elst", 0, 1, &[&words(&[1, duration, 0]), &[0, 1, 0, 0]]);
    let edits = bmff_box(b"edts", &[&edit_list]);
    let media_header = full_box(
        b"mdhd",
        0,
        0,
        &[&words(&[0, 0, TIMESCALE, duration]), &[0x55, 0xc4, 0, 0]],
    );
    let video_header = full_box(b"vmhd", 0, 1, &[&[0; 8]]);
    let data_reference = full_box(
        b"dref",
        0,
        0,
        &[&words(&[1]), &full_box(b"url ", 0, 1, &[])],
    );
    let data_information = bmff_box(b"dinf", &[&data_reference]);

    let mut compressor = [0u8; 32];
    compressor[0] = 4;
    compressor[1..5].copy_from_slice(b"sakz");
    // NOTE: Frames may refer to earlier ones, and use intra prediction
    let constraints = full_box(b"ccst", 0, 0, &[&words(&[(1 << 30) | (15 << 26)])]);
    let entry = bmff_box(
        b"av01",
        &[
            &[0; 6],
            &1u16.to_be_bytes(),
            &[0; 16],
            &(width as u16).to_be_bytes(),
            &(height as u16).to_be_bytes(),
            &words(&[0x0048_0000, 0x0048_0000, 0]),
            &1u16.to_be_bytes(),
            &compressor,
            &[0x00, 0x18, 0xff, 0xff],
            &bmff_box(b"av1C", &[av1c]),
            &colour(true),
            &constraints,
        ],
    );
    let descriptions = full_box(b"stsd", 0, 0, &[&words(&[1]), &entry]);
    let times = full_box(b"stts", 0, 0, &[&words(&[1, count, ticks])]);
    let chunks = full_box(b"stsc", 0, 0, &[&words(&[1, 1, count, 1])]);
    let sizes: Vec<u32> = samples.iter().map(|s| s.data.len() as u32).collect();
    let sizes = full_box(b"stsz", 0, 0, &[&words(&[0, count]), &words(&sizes)]);
    let offsets = full_box(b"stco", 0, 0, &[&words(&[1, data_start])]);
    let mut tables = vec![descriptions, times];
    if samples.iter().any(|s| !s.key) {
        let keys: Vec<u32> = (1..=count)
            .filter(|&n| samples[n as usize - 1].key)
            .collect();
        tables.push(full_box(
            b"stss",
            0,
            0,
            &[&words(&[keys.len() as u32]), &words(&keys)],
        ));
    }
    tables.extend([chunks, sizes, offsets]);
    let tables: Vec<&[u8]> = tables.iter().map(|t| t.as_slice()).collect();
    let sample_table = bmff_box(b"stbl", &tables);
    let media_information = bmff_box(b"minf", &[&video_header, &data_information, &sample_table]);
    let media = bmff_box(
        b"mdia",
        &[&media_header, &picture_handler(), &media_information],
    );
    let track = bmff_box(b"trak", &[&track_header, &edits, &media]);
    bmff_box(b"moov", &[&header, &track])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The boxes at the top of `file`, by type.
    fn top_boxes(file: &[u8]) -> Vec<String> {
        let mut kinds = Vec::new();
        let mut rest = file;
        while rest.len() >= 8 {
            let size = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
            kinds.push(String::from_utf8_lossy(&rest[4..8]).into_owned());
            rest = &rest[size..];
        }
        assert!(rest.is_empty(), "boxes fill the file");
        kinds
    }

    fn gradient(k: usize) -> Result<Vec<u8>> {
        Ok((0..33 * 17)
            .flat_map(|i| [(i * 7 + k * 20) as u8, (i / 33 * 15) as u8, 128, 255])
            .collect())
    }

    #[test]
    fn writes_a_still_image() {
        let file = encode(33, 17, 1, 0.1, &gradient).unwrap();
        assert_eq!(top_boxes(&file), ["ftyp", "meta", "mdat"]);
        assert_eq!(&file[8..12], b"avif");
    }

    #[test]
    fn writes_a_looping_sequence() {
        let file = encode(33, 17, 5, 0.1, &gradient).unwrap();
        assert_eq!(top_boxes(&file), ["ftyp", "meta", "moov", "mdat"]);
        assert_eq!(&file[8..12], b"avis");
        let at = |kind: &[u8]| file.windows(4).position(|w| w == kind).unwrap();
        // NOTE: Five frames of 100 ticks, and the flag repeating them
        let stts = at(b"stts");
        assert_eq!(&file[stts + 8..stts + 20], &words(&[1, 5, 100])[..]);
        let elst = at(b"elst");
        assert_eq!(file[elst + 7], 1);
    }

    #[test]
    fn drops_temporal_delimiters() {
        // NOTE: A temporal delimiter, then a frame OBU of 2 bytes
        let data = [0x12, 0x00, 0x32, 0x02, 0xaa, 0xbb];
        assert_eq!(
            without_temporal_delimiters(&data).unwrap(),
            [0x32, 0x02, 0xaa, 0xbb]
        );
        assert!(without_temporal_delimiters(&[0x32, 0x05, 0xaa]).is_err());
    }
}
