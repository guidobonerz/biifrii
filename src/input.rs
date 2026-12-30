//! Tastatur, Maus und Gamecontroller, zu einer Eingabe zusammengeführt.

use crate::game::Pad;
use gilrs::{Axis, Button, EventType, Gilrs};
use macroquad::prelude::*;

const DEADZONE: f32 = 0.2;

pub struct Controls {
    pads: Option<Gilrs>,
    jump: bool,
    pub pause: bool,
    pub music: bool,
    /// Hilfe auf oder zu, Blättern (-1, 1), Zurück
    pub help: bool,
    pub leaf: i32,
    pub back: bool,
    /// Setup öffnen (Taste bzw. X in der Pause), Zeile wechseln (-1, 1), Ändern
    pub setup: bool,
    pub west: bool,
    pub line: i32,
    pub confirm: bool,
    tilt: IVec2,
    /// Stick und Steuerkreuz zusammen, für die Spielekonsole
    pub lever: Vec2,
    /// Inventar öffnen
    pub bag: bool,
    cycle: i32,
    /// Aktionstaste erst nach dem Loslassen wieder melden
    quiet: bool,
    /// Mauszeiger gefangen: Maus dreht die Kamera.
    grabbed: bool,
    mouse: Vec2,
}

/// Runde Totzone, danach volle Auflösung bis zum Rand.
fn stick(x: f32, y: f32) -> Vec2 {
    let v = vec2(x, -y);
    let l = v.length();
    if l < DEADZONE { Vec2::ZERO } else { v / l * ((l - DEADZONE) / (0.92 - DEADZONE)).min(1.0) }
}

impl Controls {
    pub fn new() -> Self {
        let pads = Gilrs::new().map_err(|e| eprintln!("Controller nicht verfügbar: {e}")).ok();
        Controls { pads, jump: false, pause: false, music: false, help: false, leaf: 0, back: false, setup: false, west: false, line: 0, confirm: false, tilt: IVec2::ZERO, lever: Vec2::ZERO, bag: false, cycle: 0, quiet: false, grabbed: false, mouse: Vec2::ZERO }
    }

    pub fn has_pad(&self) -> bool {
        self.pads.as_ref().is_some_and(|g| g.gamepads().next().is_some())
    }

    pub fn grab(&mut self, on: bool) {
        if self.grabbed != on {
            self.grabbed = on;
            set_cursor_grab(on);
            show_mouse(!on);
            self.mouse = mouse_position().into();
        }
    }

    /// Einmal pro Bild aufrufen. Liefert Eingabe und Mausdrehung (Winkel in Radiant).
    pub fn poll(&mut self) -> (Pad, Vec2) {
        let axis = |neg: KeyCode, pos: KeyCode| is_key_down(pos) as i32 as f32 - is_key_down(neg) as i32 as f32;
        let mut pad = Pad {
            mv: vec2(axis(KeyCode::A, KeyCode::D), axis(KeyCode::W, KeyCode::S)),
            look: vec2(axis(KeyCode::Left, KeyCode::Right) + axis(KeyCode::Q, KeyCode::E), axis(KeyCode::Up, KeyCode::Down)),
            // Rennen ist der Normalfall, Shift bremst zum genauen Zielen
            run: !(is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift)),
            jump: false,
            jump_held: is_key_down(KeyCode::Space),
            act: is_key_down(KeyCode::F) || (self.grabbed && is_mouse_button_down(MouseButton::Left)),
            toss: is_key_down(KeyCode::R) || (self.grabbed && is_mouse_button_down(MouseButton::Right)),
            dig: is_key_down(KeyCode::G),
            shoot: is_key_down(KeyCode::V) || (self.grabbed && is_mouse_button_down(MouseButton::Middle)),
            cycle: 0,
            dive: is_key_down(KeyCode::C) || is_key_down(KeyCode::LeftControl),
        };
        self.jump |= is_key_pressed(KeyCode::Space);
        self.bag = [KeyCode::T, KeyCode::I, KeyCode::Tab].into_iter().any(is_key_pressed);
        let wheel = mouse_wheel().1;
        if wheel != 0.0 {
            self.cycle = if wheel < 0.0 { 1 } else { -1 };
        }
        self.pause = is_key_pressed(KeyCode::P);
        self.music = is_key_pressed(KeyCode::M);
        self.help = is_key_pressed(KeyCode::H) || is_key_pressed(KeyCode::F1);
        self.back = false;
        let hit = |a: KeyCode, b: KeyCode| (is_key_pressed(a) || is_key_pressed(b)) as i32;
        self.setup = is_key_pressed(KeyCode::O) || is_key_pressed(KeyCode::F2);
        self.west = false;
        self.confirm = is_key_pressed(KeyCode::Enter);
        self.line = hit(KeyCode::Down, KeyCode::S) - hit(KeyCode::Up, KeyCode::W);
        self.leaf = hit(KeyCode::Right, KeyCode::D) - hit(KeyCode::Left, KeyCode::A);

        // Steuerkreuz: im Spiel Gegenstände, in Menüs die Markierung
        let mut cross = Vec2::ZERO;
        if let Some(g) = &mut self.pads {
            // Ereignisse melden auch neu angesteckte Controller.
            while let Some(ev) = g.next_event() {
                match ev.event {
                    EventType::ButtonPressed(Button::South, _) => {
                        self.jump = true;
                        self.confirm = true;
                    }
                    EventType::ButtonPressed(Button::West, _) => self.west = true,
                    EventType::ButtonPressed(Button::LeftTrigger, _) => {
                        self.bag = true;
                        self.leaf = -1;
                    }
                    EventType::ButtonPressed(Button::DPadLeft, _) => self.cycle = -1,
                    EventType::ButtonPressed(Button::DPadRight, _) => self.cycle = 1,
                    EventType::ButtonPressed(Button::RightTrigger, _) => self.leaf = 1,
                    EventType::ButtonPressed(Button::RightThumb, _) => self.help = true,
                    EventType::ButtonPressed(Button::East, _) => self.back = true,
                    EventType::ButtonPressed(Button::Start, _) => self.pause = true,
                    EventType::ButtonPressed(Button::Select, _) => self.music = true,
                    _ => {}
                }
            }
            for (_, p) in g.gamepads() {
                let on = |b: Button| p.is_pressed(b);
                let dpad = vec2(
                    on(Button::DPadRight) as i32 as f32 - on(Button::DPadLeft) as i32 as f32,
                    on(Button::DPadDown) as i32 as f32 - on(Button::DPadUp) as i32 as f32,
                );
                pad.mv += stick(p.value(Axis::LeftStickX), p.value(Axis::LeftStickY));
                cross += dpad;
                pad.look += stick(p.value(Axis::RightStickX), p.value(Axis::RightStickY));
                let trigger = p.button_data(Button::RightTrigger2).is_some_and(|d| d.value() > 0.3);
                pad.toss |= trigger || on(Button::RightTrigger2) || on(Button::RightTrigger);
                let left = p.button_data(Button::LeftTrigger2).is_some_and(|d| d.value() > 0.3);
                pad.shoot |= left || on(Button::LeftTrigger2);
                pad.act |= on(Button::West);
                pad.dive |= on(Button::East);
                pad.dig |= on(Button::North);
                pad.jump_held |= on(Button::South);
            }
        }
        pad.mv = pad.mv.clamp_length_max(1.0);
        pad.look = pad.look.clamp_length_max(1.0);
        let arrows = vec2(axis(KeyCode::Left, KeyCode::Right), axis(KeyCode::Up, KeyCode::Down));
        self.lever = (pad.mv + cross + arrows).clamp(Vec2::splat(-1.0), Vec2::splat(1.0));
        // Stick und Steuerkreuz blättern in Menüs je Ausschlag einen Schritt
        let step = |v: f32| if v > 0.6 { 1 } else if v < -0.6 { -1 } else { 0 };
        let tilt = ivec2(step(pad.mv.x + cross.x), step(pad.mv.y + cross.y));
        if tilt.x != 0 && tilt.x != self.tilt.x {
            self.leaf = tilt.x;
        }
        if tilt.y != 0 && tilt.y != self.tilt.y {
            self.line = tilt.y;
        }
        self.tilt = tilt;
        pad.jump = self.jump;
        pad.cycle = self.cycle;
        self.quiet &= pad.act;
        pad.act &= !self.quiet;

        let now: Vec2 = mouse_position().into();
        let turn = if self.grabbed { (now - self.mouse) * 0.0035 } else { Vec2::ZERO };
        self.mouse = now;
        (pad, turn)
    }

    /// Einmalige Tastendrücke wurden von einem Simulationsschritt verarbeitet.
    pub fn consume_presses(&mut self) {
        self.jump = false;
        self.cycle = 0;
    }

    /// Ein Menü wurde geschlossen: Die noch gedrückte Aktionstaste zählt nicht mehr.
    pub fn hush(&mut self) {
        self.quiet = true;
    }
}
