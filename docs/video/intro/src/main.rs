#[cfg(all(
    not(test),
    feature = "dynamic-linking",
    any(target_os = "macos", target_os = "linux"),
    not(target_feature = "crt-static"),
))]
use fframes_dylib as _;

use std::path::PathBuf;
use std::process::ExitCode;

use agent_bus_intro::{AgentBusLaunchVideo, HEIGHT, WIDTH, ui::FONT_SANS};
use fframes::{EncoderOptions, MediaDirectory, RenderOptions, YuvMatrix, cli};
use fframes_skia_renderer::{
    SkiaFFramesRenderer, SkiaPipelineConcurrencyPolicy, SkiaPipelineConfig, vulkan::SkiaVulkanCtx,
};

fn resolve_media_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("AGENT_BUS_VIDEO_MEDIA_DIR")
        && !dir.trim().is_empty()
    {
        return PathBuf::from(dir);
    }
    PathBuf::from("media")
}

fn main() -> ExitCode {
    let media_path = resolve_media_dir();
    let media_dir = MediaDirectory::read_folder(&media_path)
        .expect("read media directory (run tools/soundtrack.py and ensure fonts exist in media/)");
    let media = media_dir
        .process_media_source()
        .expect("decode fonts and stereo audio in media/");

    let has_voice = ["vo_1.wav", "vo_2.wav", "vo_3.wav", "vo_4.wav"]
        .iter()
        .all(|name| media_path.join(name).exists());

    let video = AgentBusLaunchVideo::new(has_voice);
    let gpu = SkiaVulkanCtx::new(WIDTH, HEIGHT).expect("Vulkan Skia GPU context");

    cli::new(
        &video,
        RenderOptions {
            media: Some(&media),
            default_font: FONT_SANS,
            video_encoder_options: EncoderOptions {
                preferred_encoder: Some("libx264"),
                color_matrix: YuvMatrix::Bt709,
                codec_params: Some(&[("crf", "19"), ("preset", "medium"), ("tune", "animation")]),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .default_output("agent-bus-launch-1080p60.mp4")
    .backend(
        SkiaFFramesRenderer::new_vulkan(
            &gpu,
            SkiaPipelineConfig {
                concurrency_policy: SkiaPipelineConcurrencyPolicy::MaxPerformance,
                ..Default::default()
            },
        )
        .expect("Skia Vulkan renderer"),
    )
    .run()
}
