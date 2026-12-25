use eframe::egui::{Color32, ColorImage, Context, Painter, Pos2, Rect, TextureHandle, TextureOptions, pos2};
use image::AnimationDecoder;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::time::{Duration, Instant};

const EDGE: u32 = 2560;
const VIDEO: [usize; 2] = [1280, 720];
const RATE: u32 = 24;

type Frame = Result<ColorImage, String>;

pub struct Backdrop {
    frames: Receiver<Frame>,
    texture: Option<TextureHandle>,
}

fn convert(picture: image::RgbaImage, edge: u32) -> ColorImage {
    let large = picture.width().max(picture.height()) > edge;
    let picture = if large { image::DynamicImage::from(picture).thumbnail(edge, edge).to_rgba8() } else { picture };
    let size = [picture.width() as usize, picture.height() as usize];
    ColorImage::from_rgba_unmultiplied(size, picture.as_raw())
}

fn play_gif(path: &Path, edge: u32, send: &impl Fn(Frame) -> bool) -> Result<(), String> {
    loop {
        let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
        let decoder = image::codecs::gif::GifDecoder::new(BufReader::new(file)).map_err(|error| error.to_string())?;
        let mut count = 0;
        for frame in decoder.into_frames() {
            let started = Instant::now();
            let frame = frame.map_err(|error| error.to_string())?;
            let delay = Duration::from(frame.delay()).max(Duration::from_millis(20));
            if !send(Ok(convert(frame.into_buffer(), edge))) {
                return Ok(());
            }
            count += 1;
            std::thread::sleep(delay.saturating_sub(started.elapsed()));
        }
        if count < 2 {
            return Ok(());
        }
    }
}

fn play_video(path: &Path, send: &impl Fn(Frame) -> bool) -> Result<(), String> {
    let [width, height] = VIDEO;
    let filter =
        format!("scale={width}:{height}:force_original_aspect_ratio=increase,crop={width}:{height},fps={RATE}");
    let mut command = Command::new("ffmpeg");
    command.args(["-v", "error", "-stream_loop", "-1", "-i"]).arg(path);
    command.args(["-an", "-vf", &filter, "-f", "rawvideo", "-pix_fmt", "rgba", "-"]);
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    let mut child =
        command.spawn().map_err(|_| "Video backgrounds need ffmpeg. Install it, then pick the video again.")?;
    let mut out = child.stdout.take().ok_or("The video couldn't be played.")?;
    let mut raw = vec![0; width * height * 4];
    let mut next = Instant::now();
    let mut shown = false;
    while out.read_exact(&mut raw).is_ok() && send(Ok(ColorImage::from_rgba_unmultiplied(VIDEO, &raw))) {
        shown = true;
        next = (next + Duration::from_secs(1) / RATE).max(Instant::now());
        std::thread::sleep(next - Instant::now());
    }
    let _ = child.kill();
    let _ = child.wait();
    if shown { Ok(()) } else { Err("That video couldn't be played.".into()) }
}

fn play(path: &Path, edge: u32, send: &impl Fn(Frame) -> bool) -> Result<(), String> {
    let kind = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    match kind.as_str() {
        "gif" => play_gif(path, edge, send),
        "mp4" | "webm" | "mov" | "mkv" | "avi" | "m4v" => play_video(path, send),
        _ => {
            let raw = std::fs::read(path).map_err(|_| "The background picture has been moved or deleted.")?;
            let picture = image::load_from_memory(&raw).map_err(|_| "That picture couldn't be opened.")?;
            send(Ok(convert(picture.to_rgba8(), edge)));
            Ok(())
        }
    }
}

impl Backdrop {
    pub fn open(path: PathBuf, ctx: Context) -> Self {
        let (sender, frames): (SyncSender<Frame>, _) = sync_channel(1);
        let edge = ctx.input(|i| i.max_texture_side).min(EDGE as usize) as u32;
        std::thread::spawn(move || {
            let send = |frame| {
                let sent = sender.send(frame).is_ok();
                ctx.request_repaint();
                sent
            };
            if let Err(error) = play(&path, edge, &send) {
                send(Err(error));
            }
        });
        Self { frames, texture: None }
    }

    #[cfg(test)]
    pub fn showing(&self) -> bool {
        self.texture.is_some()
    }

    pub fn update(&mut self, ctx: &Context) -> Result<(), String> {
        match self.frames.try_recv() {
            Ok(Ok(frame)) => match &mut self.texture {
                Some(texture) => texture.set(frame, TextureOptions::LINEAR),
                None => self.texture = Some(ctx.load_texture("backdrop", frame, TextureOptions::LINEAR)),
            },
            Ok(Err(error)) => return Err(error),
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => {}
        }
        Ok(())
    }

    pub fn paint(&self, painter: &Painter, rect: Rect, dim: f32) {
        let Some(texture) = &self.texture else { return };
        let size = texture.resolution_vec2();
        let cover = (rect.width() / size.x).max(rect.height() / size.y);
        let used = rect.size() / (size * cover);
        let corner: Pos2 = pos2(0.5, 0.5) - used / 2.0;
        painter.image(texture.id(), rect, Rect::from_min_size(corner, used), Color32::WHITE);
        painter.rect_filled(rect, 0, Color32::from_black_alpha((dim * 255.0) as u8));
    }
}
