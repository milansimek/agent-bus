//! `agent-bus` — 20.0-second Director's Cut launch video (1920x1080 @ 60 fps, Skia Vulkan GPU).

pub mod scenes;
pub mod shaders;
pub mod timing;
pub mod ui;

use fframes::{
    AudioMap, AudioTimestamp::*, AudioTrack, Color, Ducking, Duration, FFramesContext, Frame,
    Scene, Scenes, Svgr, Video,
};

use scenes::{
    Act1HookScene, Act2LocalScene, Act3TailnetScene, Act4MontageScene, Act5FinaleScene,
};
pub use timing::{FPS, HEIGHT, TOTAL_DUR, WIDTH};
use ui::{OBSIDIAN, global_defs};

pub struct AgentBusLaunchVideo {
    has_voice: bool,
    act1: Act1HookScene,
    act2: Act2LocalScene,
    act3: Act3TailnetScene,
    act4: Act4MontageScene,
    act5: Act5FinaleScene,
}

impl AgentBusLaunchVideo {
    pub fn new(has_voice: bool) -> Self {
        Self {
            has_voice,
            act1: Act1HookScene { has_voice },
            act2: Act2LocalScene::new(has_voice),
            act3: Act3TailnetScene::new(has_voice),
            act4: Act4MontageScene::new(),
            act5: Act5FinaleScene::new(has_voice),
        }
    }
}

impl std::fmt::Debug for AgentBusLaunchVideo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgentBusLaunchVideo")
            .field("has_voice", &self.has_voice)
            .finish()
    }
}

impl Video for AgentBusLaunchVideo {
    const FPS: usize = FPS;
    const WIDTH: usize = WIDTH;
    const HEIGHT: usize = HEIGHT;
    const BACKGROUND_COLOR: Color = Color::hex(OBSIDIAN);

    fn duration(&self) -> Duration<'_> {
        Duration::Auto
    }

    fn audio(&self) -> AudioMap<'_> {
        let mut score = AudioTrack::new("score_20s.wav", Second(0.0)..Second(TOTAL_DUR));
        if self.has_voice {
            score = score.gain_db(-5.5).duck(Ducking {
                depth_db: -5.0,
                ..Default::default()
            });
        } else {
            score = score.gain_db(-0.5);
        }
        AudioMap::from([score])
    }

    fn define_scenes(&self) -> Scenes<'_> {
        Scenes::from(vec![
            &self.act1 as &dyn Scene,
            &self.act2,
            &self.act3,
            &self.act4,
            &self.act5,
        ])
    }

    fn render_frame<'a>(&'a self, frame: Frame, ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        fframes::svgr!(
            <svg xmlns="http://www.w3.org/2000/svg" width={WIDTH} height={HEIGHT} viewBox="0 0 1920 1080">
                {global_defs()}
                {ctx.render_scenes(&frame)}
            </svg>
        )
    }
}
