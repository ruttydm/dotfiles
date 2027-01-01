//! The characters. What they wear is the model family, and how they move is what they are doing.

use crate::geom::{P3, Pen, rot_x, still};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kit {
    /// Claude Opus: an orange wizard.
    Opus,
    /// Claude Fable: a white wizard with a gold band.
    Fable,
    /// Claude Sonnet and Haiku: an apprentice with a cap.
    Sonnet,
    /// Gemini: a knight in blue with a red plume.
    Gemini,
    /// GPT: a green ranger with a hood.
    Gpt,
    /// Grok: a dark viking with horns.
    Grok,
    /// GLM: a farmer in purple with a straw hat.
    Glm,
    /// Any other model.
    Other,
}

enum Hat {
    Wizard,
    Cap,
    Helm,
    Hood,
    Horns,
    Straw,
    None,
}

impl Kit {
    pub fn of(model: &str) -> Kit {
        let m = model.to_ascii_lowercase();
        let has = |s: &str| m.contains(s);
        if has("opus") {
            Kit::Opus
        } else if has("fable") || has("mythos") {
            Kit::Fable
        } else if has("claude") || has("sonnet") || has("haiku") {
            Kit::Sonnet
        } else if has("gemini") {
            Kit::Gemini
        } else if has("gpt") || has("codex") {
            Kit::Gpt
        } else if has("grok") {
            Kit::Grok
        } else if has("glm") {
            Kit::Glm
        } else {
            Kit::Other
        }
    }

    /// Robe, trousers and hat.
    fn colors(self) -> (u32, u32, u32, Hat) {
        match self {
            Kit::Opus => (0xc8622d, 0x8f3d1b, 0xb4501f, Hat::Wizard),
            Kit::Fable => (0xece6d8, 0xb9ae95, 0xf6f2e8, Hat::Wizard),
            Kit::Sonnet => (0xd98a52, 0x8f4a22, 0x8f3d1b, Hat::Cap),
            Kit::Gemini => (0x3f6fc4, 0x27437f, 0x9fb4d6, Hat::Helm),
            Kit::Gpt => (0x3c9a78, 0x1f5b47, 0x2c7a5e, Hat::Hood),
            Kit::Grok => (0x3a3a40, 0x232327, 0x55555e, Hat::Horns),
            Kit::Glm => (0x8a62b8, 0x563a78, 0xe0c270, Hat::Straw),
            Kit::Other => (0x9a9488, 0x6a655c, 0x6a655c, Hat::None),
        }
    }

    pub fn color(self) -> u32 {
        self.colors().0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Mine,
    Smith,
    Cast,
    Fish,
    Sit,
    Wave,
    Walk,
    Stand,
    Lie,
    Grave,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    None,
    Pick,
    Hammer,
    Staff,
    Rod,
}

pub struct Look {
    pub kit: Kit,
    pub pose: Pose,
    pub tool: Tool,
    pub yaw: f32,
    /// Puts people out of step with each other.
    pub phase: f32,
    pub size: f32,
}

const SKIN: u32 = 0xd9a577;
const WOOD: u32 = 0x7a5230;
const GOLD: u32 = 0xffd75e;

fn bed(s: &mut Pen, robe: u32, time: f32) {
    let breath = (time * 1.4).sin() * 0.02;
    s.block([0.0; 3], [1.0, 0.1, 2.3], 0x7a5a3a);
    s.block([0.0, 0.1, 0.15], [0.9, 0.2 + breath, 1.6], robe);
    s.cone_bent([0.0, 1.45, 0.0], 0.26, 0.24, 0.4, 6, SKIN, [0.0; 2], |p| [p[0], 0.3 + p[2], -(p[1] - 0.72)]);
    s.block([0.0, 0.1, -1.0], [0.7, 0.14, 0.4], 0xe8e0cc);
}

fn grave(s: &mut Pen, time: f32) {
    s.block([0.0; 3], [0.9, 1.0, 0.28], 0x8d8d86);
    s.cone([0.0, 1.0, 0.0], 0.45, 0.3, 0.22, 8, 0x8d8d86);
    s.block([0.0, 0.55, 0.16], [0.5, 0.1, 0.05], 0x55554f);
    s.block([0.0, 0.35, 0.16], [0.1, 0.45, 0.05], 0x55554f);
    s.cone([0.0, 0.0, 0.55], 0.7, 0.5, 0.12, 7, 0x6b5234);
    let f = 0.35 + (time * 1.5).sin() * 0.12;
    s.cone([0.95, f, 0.2], 0.1, 0.36, 1.0, 7, 0xdfe7ee);
    s.cone([0.95, f + 1.0, 0.2], 0.36, 0.12, 0.35, 7, 0xdfe7ee);
    s.block([0.85, f + 0.95, 0.5], [0.08, 0.12, 0.08], 0x333333);
    s.block([1.07, f + 0.95, 0.5], [0.08, 0.12, 0.08], 0x333333);
}

pub fn person(s: &mut Pen, [u, y, v]: P3, look: &Look, t: f32) {
    let (robe, legs, hat_color, hat) = look.kit.colors();
    let (z, time) = (look.size, t + look.phase);
    s.at(u, y, v, look.yaw, z);
    match look.pose {
        Pose::Lie => return bed(s, robe, time),
        Pose::Grave => return grave(s, time),
        _ => {}
    }
    // Arms and legs as angles, how high the body floats, and how far it leans forward.
    let mut left = 0.1f32;
    let right;
    let (mut leg_l, mut leg_r, mut lift, mut lean) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    match look.pose {
        Pose::Mine | Pose::Smith => {
            let c = (time * 1.15).rem_euclid(1.0);
            let a = if c < 0.6 { c / 0.6 } else { 1.0 - (c - 0.6) / 0.4 };
            right = 0.5 + a * 2.1;
            left = if look.pose == Pose::Mine { right - 0.1 } else { 0.5 };
            lean = 0.12 - 0.1 * a;
        }
        Pose::Cast => {
            right = 1.7 + (time * 2.0).sin() * 0.25;
            left = 1.5 + (time * 2.0).cos() * 0.25;
            lift = 0.06 + (time * 2.0).sin() * 0.05;
        }
        Pose::Fish => {
            right = 1.15 + (time * 0.9).sin() * 0.06;
            left = 1.05;
        }
        Pose::Sit => {
            lift = -0.55;
            (leg_l, leg_r) = (1.45, 1.45);
            left = 0.7;
            right = 0.75 + (time * 1.3).sin() * 0.1;
        }
        Pose::Wave => {
            right = 2.7 + (time * 9.0).sin() * 0.35;
            lift = (time * 4.5).sin().abs() * 0.18;
        }
        Pose::Walk => {
            let w = (t * 9.0 + look.phase).sin();
            (leg_l, leg_r) = (w * 0.7, -w * 0.7);
            left = -w * 0.6;
            right = w * 0.6;
            lift = (t * 9.0 + look.phase).cos().abs() * 0.06;
        }
        _ => {
            left = 0.08 + time.sin() * 0.05;
            right = -left;
        }
    }
    // A shadow under the feet.
    s.cone([0.0, 0.01, 0.0], 0.5, 0.5, 0.015, 9, 0x2c3a1c);
    s.at(u, y + lift * z, v, look.yaw, z);
    let body = move |p: P3| rot_x(p, -lean, [0.0, 0.75, 0.0]);
    let arm = move |a: f32| move |p: P3| body(rot_x(p, a, [0.0, 1.42, 0.0]));
    for (x, a) in [(-0.17, leg_l), (0.17, leg_r)] {
        s.block_bent([x, 0.0, 0.0], [0.24, 0.75, 0.28], legs, |p| rot_x(p, a, [0.0, 0.72, 0.0]));
    }
    if matches!(hat, Hat::Wizard) && look.pose != Pose::Sit {
        s.cone([0.0, 0.12, 0.0], 0.46, 0.33, 0.7, 7, robe);
    }
    s.cone_bent([0.0, 0.7, 0.0], 0.33, 0.42, 0.78, 6, robe, [0.0; 2], body);
    s.block_bent([0.0, 0.72, 0.0], [0.66, 0.12, 0.5], 0x4a3320, body);
    for (x, a) in [(-0.5, left), (0.5, right)] {
        s.block_bent([x, 0.86, 0.0], [0.2, 0.6, 0.22], robe, arm(a));
        s.block_bent([x, 0.72, 0.0], [0.18, 0.16, 0.2], SKIN, arm(a));
    }
    match look.tool {
        Tool::Pick => {
            s.block_bent([0.5, 0.76, 0.45], [0.08, 0.08, 1.2], WOOD, arm(right));
            s.block_bent([0.5, 0.45, 1.0], [0.1, 0.75, 0.14], 0xb9c0c9, arm(right));
        }
        Tool::Hammer => {
            s.block_bent([0.5, 0.76, 0.35], [0.08, 0.08, 0.8], WOOD, arm(right));
            s.block_bent([0.5, 0.64, 0.78], [0.26, 0.34, 0.24], 0x9aa2ab, arm(right));
        }
        Tool::Staff => {
            s.cone([0.62, 0.0, 0.5], 0.05, 0.05, 2.1, 5, 0x6b4526);
            s.glow(true);
            s.cone([0.62, 2.0, 0.5], 0.0, 0.16, 0.12, 6, GOLD);
            s.cone([0.62, 2.1, 0.5], 0.16, 0.0, 0.3, 6, GOLD);
            s.glow(false);
        }
        Tool::Rod => {
            let w = (time * 0.9).sin() * 0.1;
            let c = [
                [0.45, 0.95, 0.5], [0.53, 0.95, 0.5], [0.53, 1.02, 0.5], [0.45, 1.02, 0.5],
                [0.47, 2.0 + w, 2.5], [0.5, 2.0 + w, 2.5], [0.5, 2.03 + w, 2.5], [0.47, 2.03 + w, 2.5],
            ];
            s.solid(&c, &[&[0, 1, 2, 3], &[4, 5, 6, 7], &[0, 1, 5, 4], &[1, 2, 6, 5], &[2, 3, 7, 6], &[3, 0, 4, 7]], 0x8a5d33, still);
            let low = -0.45 / z;
            s.block([0.485, low, 2.5], [0.025, 2.0 - low + w, 0.025], 0xe8ecf0);
            s.cone([0.485, low - 0.05 + w * 0.3, 2.5], 0.11, 0.11, 0.16, 6, 0xe04a3a);
        }
        Tool::None => {}
    }
    s.cone_bent([0.0, 1.48, 0.0], 0.24, 0.29, 0.26, 7, SKIN, [0.0; 2], body);
    let hair = if matches!(hat, Hat::Hood) { hat_color } else { 0x5b3a1e };
    s.cone_bent([0.0, 1.74, 0.0], 0.29, 0.2, 0.2, 7, hair, [0.0; 2], body);
    for x in [-0.1, 0.1] {
        s.block_bent([x, 1.62, 0.27], [0.06, 0.09, 0.03], 0x221a14, body);
    }
    match hat {
        Hat::Wizard => {
            s.cone_bent([0.0, 1.76, 0.0], 0.58, 0.54, 0.07, 9, hat_color, [0.0; 2], body);
            s.cone_bent([0.0, 1.83, 0.0], 0.32, 0.03, 0.85, 7, hat_color, [0.06, -0.16], body);
            s.cone_bent([0.0, 1.83, 0.0], 0.34, 0.31, 0.1, 7, 0xf1c453, [0.0; 2], body);
        }
        Hat::Cap => {
            s.cone_bent([0.0, 1.76, 0.0], 0.33, 0.26, 0.2, 7, hat_color, [0.0; 2], body);
            s.block_bent([0.0, 1.76, 0.3], [0.4, 0.06, 0.3], hat_color, body);
        }
        Hat::Helm => {
            s.cone_bent([0.0, 1.68, 0.0], 0.34, 0.2, 0.36, 7, hat_color, [0.0; 2], body);
            s.block_bent([0.0, 1.98, -0.04], [0.09, 0.34, 0.62], 0xd8423a, body);
        }
        Hat::Hood => {
            s.cone_bent([0.0, 1.42, -0.06], 0.4, 0.37, 0.3, 7, hat_color, [0.0; 2], body);
            s.cone_bent([0.0, 1.72, -0.06], 0.36, 0.08, 0.42, 7, hat_color, [0.0, -0.14], body);
        }
        Hat::Horns => {
            s.cone_bent([0.0, 1.7, 0.0], 0.33, 0.22, 0.28, 7, hat_color, [0.0; 2], body);
            s.cone_bent([-0.3, 1.84, 0.0], 0.1, 0.0, 0.42, 5, 0xe6ddc6, [-0.16, 0.0], body);
            s.cone_bent([0.3, 1.84, 0.0], 0.1, 0.0, 0.42, 5, 0xe6ddc6, [0.16, 0.0], body);
            s.block_bent([0.0, 0.6, -0.42], [0.72, 0.86, 0.06], 0x1b1b1f, body);
        }
        Hat::Straw => {
            s.cone_bent([0.0, 1.76, 0.0], 0.7, 0.62, 0.07, 10, hat_color, [0.0; 2], body);
            s.cone_bent([0.0, 1.83, 0.0], 0.32, 0.24, 0.24, 8, hat_color, [0.0; 2], body);
            s.cone_bent([0.0, 1.83, 0.0], 0.34, 0.33, 0.09, 8, 0x8a62b8, [0.0; 2], body);
        }
        Hat::None => {}
    }
    if look.pose == Pose::Wave {
        // The yellow mark that asks for an answer.
        let b = (time * 4.5).sin() * 0.06;
        s.glow(true);
        s.cone([0.0, 3.15 + b, 0.0], 0.07, 0.2, 0.62, 6, GOLD);
        s.cone([0.0, 2.88 + b, 0.0], 0.1, 0.1, 0.17, 6, GOLD);
        s.glow(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_family_has_its_own_outfit() {
        let kits = ["claude-opus-5-6", "claude-fable-5-2", "claude-haiku-5-5", "gemini-4-neon-high", "gpt-6.3-astra", "grok-5", "zai/glm-5.4", "llama"]
            .map(Kit::of);
        assert_eq!(kits, [Kit::Opus, Kit::Fable, Kit::Sonnet, Kit::Gemini, Kit::Gpt, Kit::Grok, Kit::Glm, Kit::Other]);
    }
}
