//! agent-bus — Crisp 11.2-second animated intro (1920x1080 @ 30 fps, Skia Vulkan GPU).

pub mod scenes;
pub mod theme;

use fframes::{
    AudioMap, Color, Duration, FFramesContext, Frame, Scene, Scenes, Svgr, Video, include_media_dir,
};

use scenes::{HookScene, OutroScene, SplitDemoScene};
pub use theme::{HEIGHT, WIDTH};

include_media_dir!(pub struct AgentBusIntroMedia, "media");

pub const TOTAL_SECONDS: f32 = 11.2;

pub struct AgentBusIntroVideo<'a> {
    pub media: &'a AgentBusIntroMedia,
    hook: HookScene,
    split_demo: SplitDemoScene,
    outro: OutroScene,
}

impl<'a> AgentBusIntroVideo<'a> {
    pub fn new(media: &'a AgentBusIntroMedia) -> Self {
        Self {
            media,
            hook: HookScene,
            split_demo: SplitDemoScene,
            outro: OutroScene,
        }
    }
}

impl std::fmt::Debug for AgentBusIntroVideo<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgentBusIntroVideo").finish()
    }
}

impl Video for AgentBusIntroVideo<'_> {
    const FPS: usize = 30;
    const WIDTH: usize = WIDTH;
    const HEIGHT: usize = HEIGHT;
    const BACKGROUND_COLOR: Color = Color::hex("#0B0F17");

    fn duration(&self) -> Duration<'_> {
        Duration::Auto
    }

    fn audio(&self) -> AudioMap<'_> {
        AudioMap::none()
    }

    fn define_scenes(&self) -> Scenes<'_> {
        Scenes::from(vec![
            &self.hook as &dyn Scene,
            &self.split_demo,
            &self.outro,
        ])
    }

    fn render_frame<'a>(&'a self, frame: Frame, ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let progress_w = ((frame.seconds() / TOTAL_SECONDS).clamp(0.0, 1.0) * 1920.0).max(0.5);
        fframes::svgr!(
            <svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1080" viewBox="0 0 1920 1080">
                <defs>
                    <linearGradient id="progress-grad" x1="0" y1="0" x2="1920" y2="0" gradientUnits="userSpaceOnUse">
                        <stop offset="0%" stop-color="#286AFA" />
                        <stop offset="60%" stop-color="#22D3EE" />
                        <stop offset="100%" stop-color="#34D399" />
                    </linearGradient>
                </defs>
                <rect width="1920" height="1080" fill="#0B0F17" />
                {ctx.render_scenes(&frame)}
                // Subtle continuous timeline progress bar across all 11.2s
                <rect x="0" y="1074" width="1920" height="6" fill="#1E293B" opacity="0.45" />
                <rect x="0" y="1074" width={progress_w} height="6" fill="url(#progress-grad)" />
            </svg>
        )
    }
}
