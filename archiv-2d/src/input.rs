//! Tastatur und Gamecontroller, zu einer Eingabe zusammengeführt.

use crate::player::Input;
use gilrs::{Axis, Button, EventType, Gilrs};
use macroquad::prelude::*;

const DEADZONE: f32 = 0.22;

pub struct Controls {
    pads: Option<Gilrs>,
    jump_pressed: bool,
    pub pause: bool,
}

fn axis(v: f32) -> f32 {
    if v.abs() < DEADZONE { 0.0 } else { v.signum() * ((v.abs() - DEADZONE) / (0.9 - DEADZONE)).min(1.0) }
}

impl Controls {
    pub fn new() -> Self {
        let pads = match Gilrs::new() {
            Ok(g) => Some(g),
            Err(e) => {
                eprintln!("Controller nicht verfügbar: {e}");
                None
            }
        };
        Controls { pads, jump_pressed: false, pause: false }
    }

    pub fn has_pad(&self) -> bool {
        self.pads.as_ref().is_some_and(|g| g.gamepads().next().is_some())
    }

    /// Einmal pro Bild aufrufen.
    pub fn poll(&mut self) -> Input {
        let down = |keys: &[KeyCode]| keys.iter().any(|k| is_key_down(*k));
        let left = down(&[KeyCode::A, KeyCode::Left]);
        let right = down(&[KeyCode::D, KeyCode::Right]);
        let up = down(&[KeyCode::W, KeyCode::Up]);
        let dn = down(&[KeyCode::S, KeyCode::Down]);
        let mut x = right as i32 as f32 - left as i32 as f32;
        let mut y = dn as i32 as f32 - up as i32 as f32;
        let mut held = is_key_down(KeyCode::Space);
        self.jump_pressed |= is_key_pressed(KeyCode::Space);
        self.pause = is_key_pressed(KeyCode::P);

        if let Some(g) = &mut self.pads {
            // Ereignisse melden auch neu angesteckte Controller.
            while let Some(ev) = g.next_event() {
                match ev.event {
                    EventType::ButtonPressed(Button::South | Button::East, _) => self.jump_pressed = true,
                    EventType::ButtonPressed(Button::Start, _) => self.pause = true,
                    _ => {}
                }
            }
            for (_, p) in g.gamepads() {
                x += axis(p.value(Axis::LeftStickX));
                y -= axis(p.value(Axis::LeftStickY));
                x += p.is_pressed(Button::DPadRight) as i32 as f32 - p.is_pressed(Button::DPadLeft) as i32 as f32;
                y += p.is_pressed(Button::DPadDown) as i32 as f32 - p.is_pressed(Button::DPadUp) as i32 as f32;
                held |= p.is_pressed(Button::South) || p.is_pressed(Button::East);
            }
        }
        Input { x: x.clamp(-1.0, 1.0), y: y.clamp(-1.0, 1.0), jump: self.jump_pressed, jump_held: held }
    }

    /// Der Sprungdruck wurde von einem Simulationsschritt verarbeitet.
    pub fn consume_jump(&mut self) {
        self.jump_pressed = false;
    }
}
