//! Classic Standard Windows Application Setup Wizard for Levser Browser.
//! Multi-step native Windows wizard: Welcome -> License Agreement -> Select Destination & Tasks (with Browse…) ->
//! Installing (live progress + step log) -> Completing Setup (Launch Levser Browser).
#![windows_subsystem = "windows"]
#![allow(dead_code)]

#[path = "../../src/gfx.rs"]
mod gfx;
#[path = "../../src/lang.rs"]
mod lang;
mod work;

use gfx::*;
use lang::tr;
use std::cell::RefCell;
use std::cmp::Ordering::{Equal, Greater, Less};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const W: i32 = 560;
const H: i32 = 416;

// Classic Standard Windows 11 Application Setup palette
const FRAME: u32 = 0xc5cbd3;
const WHITE: u32 = 0xffffff;
const FOOT: u32 = 0xf3f4f6;
const PANEL: u32 = 0xf8f9fb;
const LINE: u32 = 0xdfe3e8;
const INPUT_BDR: u32 = 0xc8cfd8;
const SIDEBAR: u32 = 0x161c28;
const SIDEBAR_LINE: u32 = 0x263044;
const BLUE: u32 = 0x0067c0;
const BLUE_HOV: u32 = 0x005a9e;
const BLUE_DIS: u32 = 0xb8c4d0;
const INK: u32 = 0x1b1f24;
const MUTED: u32 = 0x57606a;
const BTN_BG: u32 = 0xfefefe;
const BTN_HOV: u32 = 0xf0f2f5;
const BTN_BDR: u32 = 0xc4cbd4;
const GREEN: u32 = 0x15803d;
const DANGER: u32 = 0xd13438;

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Min,
    Close,
    Lang(usize),
    Accept(bool),
    Browse,
    Opt(usize),
    Back,
    Next,
    Cancel,
    Open,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Install,
    Update,
    Remove,
}

#[derive(PartialEq)]
enum Step {
    Welcome,
    License,
    Options,
    Working,
    Finish,
    Failed(String),
}

enum Note {
    Step(f32),
    End(Result<PathBuf, String>),
}

struct Setup {
    hwnd: HWND,
    dpi: i32,
    mode: Mode,
    step: Step,
    target: Option<PathBuf>,
    dest: PathBuf,
    lang: usize,
    accepted: bool,
    /// [desktop shortcut, start menu shortcut, launch after finish] (Remove: [delete user data, _, _])
    opts: [bool; 3],
    goal: f32,
    shown: f32,
    end: Option<Result<PathBuf, String>>,
    exe: Option<PathBuf>,
    old: Option<(String, std::cmp::Ordering)>,
    rx: Receiver<Note>,
    tx: std::sync::mpsc::Sender<Note>,
    hits: Vec<(RECT, Hit)>,
    hover: Option<Hit>,
    h1: Font,
    h2: Font,
    bold: Font,
    ui: Font,
    small: Font,
    icon: Font,
}

thread_local!(static S: RefCell<Option<Setup>> = const { RefCell::new(None) });

fn op(rgb: u32) -> u32 {
    0xff00_0000 | (rgb & 0x00ff_ffff)
}

fn inset(r: &RECT, d: i32) -> RECT {
    RECT { left: r.left + d, top: r.top + d, right: r.right - d, bottom: r.bottom - d }
}

impl Setup {
    fn s(&self, v: i32) -> i32 {
        v * self.dpi / 96
    }

    fn redraw(&self) {
        let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
    }

    fn start_work(&mut self) {
        self.step = Step::Working;
        (self.goal, self.shown) = (0.06, 0.0);
        let (tx, mode, o, lang, target, dest) = (self.tx.clone(), self.mode, self.opts, self.lang, self.target.clone(), self.dest.clone());
        std::thread::spawn(move || {
            let step = |v: f32| {
                let _ = tx.send(Note::Step(v));
            };
            let r = match (mode, target) {
                (Mode::Update, Some(exe)) => work::update(&exe, step),
                (Mode::Remove, _) => work::uninstall(o[0], step),
                _ => work::install(&dest, o[0], o[1], lang, step),
            };
            let _ = tx.send(Note::End(r));
        });
        unsafe { SetTimer(Some(self.hwnd), 1, 16, None) };
        self.redraw();
    }

    fn open_app(&mut self) {
        if let Some(e) = &self.exe {
            let _ = std::process::Command::new(e).spawn();
        }
        self.quit();
    }

    fn quit(&self) {
        let _ = unsafe { PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }

    fn tick(&mut self) {
        while let Ok(n) = self.rx.try_recv() {
            match n {
                Note::Step(v) => self.goal = v.max(self.goal),
                Note::End(r) => self.end = Some(r),
            }
        }
        if self.step == Step::Working {
            let delta = (self.goal - self.shown).max(0.0);
            self.shown = (self.shown + (delta * 0.16).max(0.02)).min(self.goal);
            let failed = matches!(self.end, Some(Err(_)));
            if failed || (self.shown >= 0.995 && self.end.is_some()) {
                self.shown = 1.0;
                let _ = unsafe { KillTimer(Some(self.hwnd), 1) };
                match self.end.take() {
                    Some(Ok(p)) => {
                        self.exe = Some(p);
                        self.step = Step::Finish;
                        if self.mode == Mode::Update {
                            self.open_app();
                        }
                    }
                    Some(Err(e)) => self.step = Step::Failed(e),
                    None => {}
                }
            }
            self.redraw();
        } else {
            let _ = unsafe { KillTimer(Some(self.hwnd), 1) };
        }
    }

    fn browse(&mut self) {
        let title = tr("Pilih Lokasi Tujuan").to_string();
        if let Some(picked) = work::pick_folder(self.hwnd, &title) {
            let needs_sub = picked
                .file_name()
                .and_then(|n| n.to_str())
                .is_none_or(|n| !n.eq_ignore_ascii_case("levser"));
            self.dest = if needs_sub { picked.join("Levser") } else { picked };
            self.redraw();
        }
    }

    fn click(&mut self, h: Hit) {
        match h {
            Hit::Min => {
                let _ = unsafe { ShowWindow(self.hwnd, SW_MINIMIZE) };
            }
            Hit::Close | Hit::Cancel if self.step != Step::Working => self.quit(),
            Hit::Open => self.open_app(),
            Hit::Lang(i) => {
                self.lang = i;
                lang::set(i);
                let title = HSTRING::from(tr("Setup Levser Browser"));
                let _ = unsafe { SetWindowTextW(self.hwnd, &title) };
                self.redraw();
            }
            Hit::Accept(v) => {
                self.accepted = v;
                self.redraw();
            }
            Hit::Browse => self.browse(),
            Hit::Opt(i) => {
                self.opts[i] = !self.opts[i];
                self.redraw();
            }
            Hit::Back => {
                self.step = match self.step {
                    Step::License => Step::Welcome,
                    Step::Options => Step::License,
                    _ => Step::Welcome,
                };
                self.redraw();
            }
            Hit::Next => match (&self.step, self.mode) {
                (Step::Welcome, Mode::Remove) => self.start_work(),
                (Step::Welcome, _) => {
                    self.step = Step::License;
                    self.redraw();
                }
                (Step::License, _) if self.accepted => {
                    self.step = Step::Options;
                    self.redraw();
                }
                (Step::Options, _) => self.start_work(),
                (Step::Failed(_), _) => self.start_work(),
                (Step::Finish, Mode::Remove) => self.quit(),
                (Step::Finish, _) => {
                    if self.opts[2] {
                        self.open_app();
                    } else {
                        self.quit();
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn win_btn(&mut self, c: &Canvas, r: RECT, text: &str, hit: Hit, primary: bool, enabled: bool) {
        let hov = enabled && self.hover == Some(hit);
        let rad = self.s(4);
        if primary {
            let fill = if !enabled { BLUE_DIS } else if hov { BLUE_HOV } else { BLUE };
            c.round(&r, rad, op(fill));
            c.text(text, &r, &self.bold, WHITE, CENTER);
        } else {
            let bdr = if !enabled { LINE } else if hov { 0x9aa3af } else { BTN_BDR };
            let fill = if !enabled { FOOT } else if hov { BTN_HOV } else { BTN_BG };
            c.round(&r, rad, op(bdr));
            c.round(&inset(&r, 1), (rad - 1).max(1), op(fill));
            c.text(text, &r, &self.ui, if enabled { INK } else { 0x9ca3af }, CENTER);
        }
        if enabled {
            self.hits.push((r, hit));
        }
    }

    fn check(&mut self, c: &Canvas, x: i32, y: i32, w: i32, text: &str, i: usize) {
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let r = rect(x, y, w, s(26));
        let hov = self.hover == Some(Hit::Opt(i));
        let b = rect(x, y + s(4), s(17), s(17));
        if self.opts[i] {
            c.round(&b, s(3), op(if hov { BLUE_HOV } else { BLUE }));
            c.text("\u{E73E}", &b, &self.icon, WHITE, CENTER);
        } else {
            c.round(&b, s(3), op(if hov { BLUE } else { 0x8b949e }));
            c.round(&inset(&b, 1), s(2), op(WHITE));
        }
        c.text(text, &RECT { left: b.right + s(10), right: r.right, ..r }, &self.ui, INK, LEFT);
        self.hits.push((r, Hit::Opt(i)));
    }

    fn radio(&mut self, c: &Canvas, x: i32, y: i32, w: i32, text: &str, value: bool) {
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let r = rect(x, y, w, s(24));
        let active = self.accepted == value;
        let hov = self.hover == Some(Hit::Accept(value));
        let b = rect(x, y + s(4), s(16), s(16));
        c.round(&b, s(8), op(if active || hov { BLUE } else { 0x8b949e }));
        c.round(&inset(&b, 2), s(6), op(WHITE));
        if active {
            c.round(&inset(&b, 4), s(4), op(BLUE));
        }
        c.text(text, &RECT { left: b.right + s(10), right: r.right, ..r }, &self.ui, INK, LEFT);
        self.hits.push((r, Hit::Accept(value)));
    }

    /// Classic left branding sidebar used on Welcome and Finish pages (standard Windows Setup Wizard).
    fn paint_sidebar(&self, c: &Canvas, top: i32, foot_y: i32) {
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let sw = s(168);
        c.fill(&rect(1, top, sw, foot_y - top), SIDEBAR);
        c.fill(&rect(1 + sw, top, 1, foot_y - top), SIDEBAR_LINE);
        let ld = s(64);
        c.logo(1 + (sw - ld) / 2, top + s(38), ld);
        c.text("Levser Browser", &rect(s(12), top + s(114), sw - s(24), s(24)), &self.bold, WHITE, CENTER);
        c.text(concat!("v", env!("CARGO_PKG_VERSION")), &rect(s(12), top + s(138), sw - s(24), s(18)), &self.small, 0x94a3b8, CENTER);

        // Subtle divider + core properties
        c.fill(&rect(s(24), top + s(174), sw - s(48), 1), SIDEBAR_LINE);
        let tags = ["Native Rust", "Ultra-Low RAM", "Brave Adblock", "Chrome Extensions"];
        for (i, label) in tags.iter().enumerate() {
            let ty = top + s(190) + i as i32 * s(24);
            c.round(&rect(s(24), ty + s(7), s(5), s(5)), s(3), op(0x38bdf8));
            c.text(label, &rect(s(36), ty, sw - s(44), s(20)), &self.small, 0xcbd5e1, LEFT);
        }
    }

    /// Classic white top banner header used on middle wizard pages (License, Destination, Installing).
    fn paint_header(&self, c: &Canvas, w: i32, top: i32, title: &str, sub: &str) -> i32 {
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let hh = s(64);
        c.fill(&rect(1, top, w - 2, hh), WHITE);
        c.fill(&rect(1, top + hh, w - 2, 1), LINE);
        c.text(title, &rect(s(24), top + s(12), w - s(92), s(24)), &self.h2, INK, LEFT);
        c.text(sub, &rect(s(24), top + s(36), w - s(92), s(20)), &self.small, MUTED, LEFT);
        c.logo(w - s(56), top + s(14), s(36));
        top + hh + 1
    }

    fn paint(&mut self, dc: HDC) {
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let (w, h) = (s(W), s(H));
        let buf = Surface::new(dc, w, h);
        let c = Canvas::new(&buf);
        self.hits.clear();

        // Standard Windows window frame + light client surface
        c.fill(&rect(0, 0, w, h), FRAME);
        c.fill(&rect(1, 1, w - 2, h - 2), PANEL);

        // Standard Windows title bar (32px)
        let cap_h = s(32);
        c.fill(&rect(1, 1, w - 2, cap_h), WHITE);
        c.fill(&rect(1, 1 + cap_h, w - 2, 1), LINE);
        c.logo(s(10), s(8), s(17));
        c.text(tr("Setup Levser Browser"), &rect(s(34), 1, w - s(130), cap_h), &self.small, INK, LEFT);

        let min_r = rect(w - s(76), 1, s(37), cap_h);
        if self.hover == Some(Hit::Min) {
            c.fill(&min_r, BTN_HOV);
        }
        c.text("\u{E921}", &min_r, &self.icon, MUTED, CENTER);
        self.hits.push((min_r, Hit::Min));

        if self.step != Step::Working {
            let cls_r = rect(w - s(39), 1, s(38), cap_h);
            let hov = self.hover == Some(Hit::Close);
            if hov {
                c.fill(&cls_r, DANGER);
            }
            c.text("\u{E8BB}", &cls_r, &self.icon, if hov { WHITE } else { MUTED }, CENTER);
            self.hits.push((cls_r, Hit::Close));
        }

        let top = cap_h + 2;
        let foot_h = s(54);
        let foot_y = h - foot_h - 1;

        match &self.step {
            Step::Welcome => {
                c.fill(&rect(1, top, w - 2, foot_y - top), WHITE);
                self.paint_sidebar(&c, top, foot_y);
                let rx = s(192);
                let rw = w - rx - s(24);
                let new_v = env!("CARGO_PKG_VERSION");

                if self.mode == Mode::Remove {
                    c.text(tr("Copot Levser"), &rect(rx, top + s(24), rw, s(30)), &self.h1, INK, LEFT);
                    c.para(tr("Aplikasi dan pintasannya akan dihapus dari komputer ini"), &rect(rx, top + s(64), rw, s(42)), &self.ui, MUTED);
                    let loc = work::install_dir().display().to_string();
                    c.text(tr("Lokasi pemasangan"), &rect(rx, top + s(122), rw, s(20)), &self.small, MUTED, LEFT);
                    let br = rect(rx, top + s(144), rw, s(30));
                    c.round(&br, s(4), op(INPUT_BDR));
                    c.round(&inset(&br, 1), s(3), op(PANEL));
                    c.text(&loc, &rect(rx + s(8), top + s(144), rw - s(16), s(30)), &self.small, INK, LEFT);
                    self.check(&c, rx, top + s(192), rw, tr("Hapus juga bookmark, riwayat, dan pengaturan"), 0);
                } else {
                    let (head, lead) = match &self.old {
                        None => (
                            tr("Selamat datang di Setup Levser Browser"),
                            lang::trf("Wizard ini akan memasang Levser Browser {} di komputermu.", &[&new_v]),
                        ),
                        Some((v, o)) => {
                            let v: &str = if v.is_empty() { "?" } else { v };
                            match o {
                                Less => (tr("Perbarui Levser"), lang::trf("Versi {} terpasang, versi {} siap dipasang", &[&v, &new_v])),
                                Equal => (tr("Levser sudah terpasang"), lang::trf("Versi {}, sama dengan installer ini", &[&v])),
                                Greater => (tr("Levser sudah terpasang"), lang::trf("Versi {} lebih baru dari installer ini ({})", &[&v, &new_v])),
                            }
                        }
                    };
                    c.para(head, &rect(rx, top + s(22), rw, s(56)), &self.h1, INK);
                    c.para(&lead, &rect(rx, top + s(86), rw, s(44)), &self.ui, INK);
                    c.para(tr("Browser cepat dengan pemblokir iklan Brave dan hemat RAM"), &rect(rx, top + s(134), rw, s(44)), &self.ui, MUTED);

                    // Clean compact language selector right on Welcome page
                    c.text(tr("Bahasa"), &rect(rx, top + s(224), rw, s(18)), &self.small, MUTED, LEFT);
                    let mut lx = rx;
                    let mut ly = top + s(246);
                    for (i, (name, _)) in lang::LANGS.iter().enumerate() {
                        let lw = c.text_width(name, &self.small) + s(16);
                        if lx + lw > rx + rw {
                            lx = rx;
                            ly += s(28);
                        }
                        let r = rect(lx, ly, lw, s(24));
                        let active = self.lang == i;
                        let hov = self.hover == Some(Hit::Lang(i));
                        if active {
                            c.round(&r, s(4), op(BLUE));
                            c.text(name, &r, &self.small, WHITE, CENTER);
                        } else {
                            c.round(&r, s(4), op(if hov { BLUE } else { LINE }));
                            c.round(&inset(&r, 1), s(3), op(if hov { BTN_HOV } else { WHITE }));
                            c.text(name, &r, &self.small, INK, CENTER);
                        }
                        self.hits.push((r, Hit::Lang(i)));
                        lx += lw + s(6);
                    }
                }
            }
            Step::License => {
                let y = self.paint_header(&c, w, top, tr("Perjanjian Lisensi"), tr("Harap baca informasi lisensi berikut sebelum melanjutkan."));
                let pad = s(24);
                let cw = w - pad * 2;
                let lic_r = rect(pad, y + s(14), cw, s(156));
                c.round(&lic_r, s(4), op(INPUT_BDR));
                c.round(&inset(&lic_r, 1), s(3), op(WHITE));
                let license_text = concat!(
                    "Levser Browser ", env!("CARGO_PKG_VERSION"), " — MIT License\n\n",
                    "Copyright (c) 2026 Levser Browser (based on Madify, MIT License).\n",
                    "Includes Brave adblock-rust engine (Mozilla Public License 2.0).\n\n",
                    "Permission is hereby granted, free of charge, to any person obtaining a copy of this software, ",
                    "to use, copy, modify, merge, publish, and distribute it under the MIT License.\n\n",
                    "THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND."
                );
                c.para(license_text, &inset(&lic_r, s(10)), &self.small, INK);

                self.radio(&c, pad, lic_r.bottom + s(14), cw, tr("Saya menyetujui perjanjian ini"), true);
                self.radio(&c, pad, lic_r.bottom + s(40), cw, tr("Saya tidak menyetujui perjanjian ini"), false);
            }
            Step::Options => {
                let y = self.paint_header(&c, w, top, tr("Pilih Lokasi Tujuan"), tr("Di mana Levser Browser harus dipasang?"));
                let pad = s(24);
                let cw = w - pad * 2;
                c.text(tr("Lokasi pemasangan"), &rect(pad, y + s(16), cw, s(20)), &self.ui, INK, LEFT);

                let browse_w = (c.text_width(tr("Telusuri…"), &self.ui) + s(28)).max(s(90));
                let path_r = rect(pad, y + s(40), cw - browse_w - s(8), s(30));
                c.round(&path_r, s(4), op(INPUT_BDR));
                c.round(&inset(&path_r, 1), s(3), op(WHITE));
                let dest_str = self.dest.display().to_string();
                c.text(&dest_str, &rect(path_r.left + s(10), path_r.top, path_r.right - path_r.left - s(20), s(30)), &self.ui, INK, LEFT);
                self.win_btn(&c, rect(path_r.right + s(8), y + s(40), browse_w, s(30)), tr("Telusuri…"), Hit::Browse, false, true);

                c.text(tr("Diperlukan ruang disk minimal 5 MB."), &rect(pad, y + s(78), cw, s(20)), &self.small, MUTED, LEFT);

                // Additional tasks
                c.fill(&rect(pad, y + s(112), cw, 1), LINE);
                c.text(tr("Tugas tambahan"), &rect(pad, y + s(124), cw, s(22)), &self.bold, INK, LEFT);
                self.check(&c, pad, y + s(152), cw, tr("Pintasan di desktop"), 0);
                self.check(&c, pad, y + s(182), cw, tr("Pintasan di menu Start"), 1);
            }
            Step::Working => {
                let (head, sub) = if self.mode == Mode::Remove {
                    (tr("Copot Levser"), tr("Mencopot Levser…"))
                } else {
                    (tr("Memasang"), tr("Harap tunggu selagi Setup memasang Levser Browser di komputermu."))
                };
                let y = self.paint_header(&c, w, top, head, sub);
                let pad = s(24);
                let cw = w - pad * 2;
                let status = match self.mode {
                    Mode::Remove => tr("Mencopot Levser…"),
                    _ if self.shown < 0.30 => tr("Menyiapkan pemasangan…"),
                    _ if self.shown < 0.75 => tr("Menyalin berkas Levser Browser…"),
                    _ => tr("Mendaftarkan Levser di Windows…"),
                };
                c.text(status, &rect(pad, y + s(18), cw - s(60), s(22)), &self.ui, INK, LEFT);
                c.text(&format!("{:.0}%", self.shown.clamp(0.0, 1.0) * 100.0), &rect(pad + cw - s(56), y + s(18), s(56), s(22)), &self.bold, BLUE, RIGHT);

                // Classic crisp Windows progress bar
                let bar = rect(pad, y + s(46), cw, s(18));
                c.round(&bar, s(3), op(INPUT_BDR));
                c.round(&inset(&bar, 1), s(2), op(0xe8ecf0));
                let fill_w = (((cw - 2) as f32) * self.shown.clamp(0.0, 1.0)) as i32;
                if fill_w > 0 {
                    c.round(&rect(pad + 1, y + s(47), fill_w.max(s(6)), s(16)), s(2), op(BLUE));
                }

                // Live step log box
                let log_r = rect(pad, y + s(78), cw, s(142));
                c.round(&log_r, s(4), op(INPUT_BDR));
                c.round(&inset(&log_r, 1), s(3), op(WHITE));
                let dest_str = self.dest.display().to_string();
                let mut lines = vec![format!("Target: {dest_str}")];
                if self.mode == Mode::Remove {
                    lines.push(tr("Mencopot Levser…").into());
                } else {
                    if self.shown >= 0.05 { lines.push(format!("• {}", tr("Menyiapkan pemasangan…"))); }
                    if self.shown >= 0.28 { lines.push(format!("• {} (Levser.exe)", tr("Menyalin berkas Levser Browser…"))); }
                    if self.shown >= 0.65 { lines.push("• Uninstall.exe + Shortcuts".into()); }
                    if self.shown >= 0.80 { lines.push(format!("• {}", tr("Mendaftarkan Levser di Windows…"))); }
                }
                c.para(&lines.join("\n"), &inset(&log_r, s(10)), &self.small, MUTED);
            }
            Step::Finish => {
                c.fill(&rect(1, top, w - 2, foot_y - top), WHITE);
                self.paint_sidebar(&c, top, foot_y);
                let rx = s(192);
                let rw = w - rx - s(24);
                if self.mode == Mode::Remove {
                    c.para(tr("Levser sudah dicopot"), &rect(rx, top + s(24), rw, s(36)), &self.h1, INK);
                    let msg = if self.opts[0] { tr("Terima kasih sudah memakai Levser") } else { tr("Data kamu tetap disimpan di komputer ini") };
                    c.para(msg, &rect(rx, top + s(70), rw, s(48)), &self.ui, MUTED);
                } else {
                    c.para(tr("Pemasangan Levser Browser Selesai"), &rect(rx, top + s(22), rw, s(56)), &self.h1, INK);
                    c.para(tr("Setup telah selesai memasang Levser Browser di komputermu."), &rect(rx, top + s(88), rw, s(46)), &self.ui, MUTED);
                    if !work::has_webview() {
                        c.para(tr("Perlu WebView2 Runtime dari Microsoft untuk membuka situs"), &rect(rx, top + s(138), rw, s(38)), &self.small, DANGER);
                    }
                    self.check(&c, rx, top + s(188), rw, tr("Jalankan Levser Browser"), 2);
                }
            }
            Step::Failed(e) => {
                let title = if self.mode == Mode::Remove { tr("Pencopotan gagal") } else { tr("Pemasangan gagal") };
                let y = self.paint_header(&c, w, top, title, tr("Tutup Levser dulu, lalu coba lagi"));
                let pad = s(24);
                let cw = w - pad * 2;
                let err_r = rect(pad, y + s(20), cw, s(96));
                c.round(&err_r, s(4), op(0xf1aeb5));
                c.round(&inset(&err_r, 1), s(3), op(0xfef2f2));
                c.para(tr(e), &inset(&err_r, s(14)), &self.ui, DANGER);
            }
        }

        // Classic standard Windows Setup Footer bar (`< Back`, `Next >` / `Install` / `Finish`, `Cancel`)
        c.fill(&rect(1, foot_y, w - 2, foot_h), FOOT);
        c.fill(&rect(1, foot_y, w - 2, 1), LINE);

        let by = foot_y + (foot_h - s(30)) / 2;
        let bh = s(30);
        let right_x = w - s(16);
        let bw = |label: &str| (c.text_width(label, &self.bold) + s(30)).max(s(88));

        match (&self.step, self.mode) {
            (Step::Welcome, Mode::Remove) => {
                let lc = tr("Batal");
                let lg = tr("Copot");
                let (wc, wg) = (bw(lc), bw(lg));
                self.win_btn(&c, rect(right_x - wc, by, wc, bh), lc, Hit::Cancel, false, true);
                self.win_btn(&c, rect(right_x - wc - s(8) - wg, by, wg, bh), lg, Hit::Next, true, true);
            }
            (Step::Welcome, _) => {
                let lc = tr("Batal");
                let ln = tr("Berikutnya >");
                let lo = tr("Buka Levser");
                let (wc, wn, wo) = (bw(lc), bw(ln), bw(lo));
                let show_open = matches!(self.old, Some((_, Equal | Greater)));
                self.win_btn(&c, rect(right_x - wc, by, wc, bh), lc, Hit::Cancel, false, true);
                self.win_btn(&c, rect(right_x - wc - s(8) - wn, by, wn, bh), ln, Hit::Next, true, true);
                if show_open {
                    self.win_btn(&c, rect(s(16), by, wo, bh), lo, Hit::Open, false, true);
                }
            }
            (Step::License, _) => {
                let lc = tr("Batal");
                let ln = tr("Berikutnya >");
                let lb = tr("< Kembali");
                let (wc, wn, wb) = (bw(lc), bw(ln), bw(lb));
                self.win_btn(&c, rect(right_x - wc, by, wc, bh), lc, Hit::Cancel, false, true);
                self.win_btn(&c, rect(right_x - wc - s(8) - wn, by, wn, bh), ln, Hit::Next, true, self.accepted);
                self.win_btn(&c, rect(right_x - wc - s(8) - wn - s(8) - wb, by, wb, bh), lb, Hit::Back, false, true);
            }
            (Step::Options, _) => {
                let lc = tr("Batal");
                let li = tr("Pasang");
                let lb = tr("< Kembali");
                let (wc, wi, wb) = (bw(lc), bw(li), bw(lb));
                self.win_btn(&c, rect(right_x - wc, by, wc, bh), lc, Hit::Cancel, false, true);
                self.win_btn(&c, rect(right_x - wc - s(8) - wi, by, wi, bh), li, Hit::Next, true, true);
                self.win_btn(&c, rect(right_x - wc - s(8) - wi - s(8) - wb, by, wb, bh), lb, Hit::Back, false, true);
            }
            (Step::Working, _) => {
                let lc = tr("Batal");
                let wc = bw(lc);
                self.win_btn(&c, rect(right_x - wc, by, wc, bh), lc, Hit::Cancel, false, false);
            }
            (Step::Finish, _) => {
                let lf = tr("Akhiri");
                let wf = bw(lf);
                self.win_btn(&c, rect(right_x - wf, by, wf, bh), lf, Hit::Next, true, true);
            }
            (Step::Failed(_), _) => {
                let lc = tr("Batal");
                let lr = tr("Coba lagi");
                let (wc, wr) = (bw(lc), bw(lr));
                self.win_btn(&c, rect(right_x - wc, by, wc, bh), lc, Hit::Cancel, false, true);
                self.win_btn(&c, rect(right_x - wc - s(8) - wr, by, wr, bh), lr, Hit::Next, true, true);
            }
        }

        drop(c);
        buf.copy_to(dc, 0, 0);
    }

    fn at(&self, x: i32, y: i32) -> Option<Hit> {
        let x = gfx::side_x(x, 1, W * self.dpi / 96);
        self.hits.iter().rev().find(|(r, _)| hit(r, x, y)).map(|(_, h)| *h)
    }
}

fn with(f: impl FnOnce(&mut Setup)) {
    S.with(|s| {
        if let Ok(mut s) = s.try_borrow_mut() {
            if let Some(s) = s.as_mut() {
                f(s);
            }
        }
    });
}

extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                with(|s| s.paint(dc));
                let _ = EndPaint(hwnd, &ps);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_TIMER => with(|s| s.tick()),
            WM_MOUSEMOVE => with(|s| {
                let h = s.at(x, y);
                if h != s.hover {
                    s.hover = h;
                    s.redraw();
                }
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
            }),
            WM_MOUSELEAVE => with(|s| {
                if s.hover.is_some() {
                    s.hover = None;
                    s.redraw();
                }
            }),
            WM_LBUTTONDOWN => {
                let mut empty = false;
                with(|s| empty = s.at(x, y).is_none());
                if empty {
                    let _ = ReleaseCapture();
                    SendMessageW(hwnd, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0)));
                }
            }
            WM_LBUTTONUP => with(|s| {
                if let Some(h) = s.at(x, y) {
                    s.click(h);
                }
            }),
            WM_KEYDOWN => with(|s| match VIRTUAL_KEY(wp.0 as u16) {
                VK_RETURN if s.step != Step::Working => s.click(Hit::Next),
                VK_ESCAPE if s.step != Step::Working => s.click(Hit::Cancel),
                _ => {}
            }),
            WM_CLOSE => {
                let mut busy = false;
                with(|s| busy = s.step == Step::Working);
                if !busy {
                    let _ = DestroyWindow(hwnd);
                }
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
    LRESULT(0)
}

/// Without a window, for WinGet and scripts. 0 success, 1 failure, 2 Levser is open, 3 a newer version is
/// installed.
fn run_silent(mode: Mode, target: Option<PathBuf>) -> i32 {
    let done = match mode {
        Mode::Remove => work::uninstall(false, |_| ()),
        Mode::Update => work::update(&target.unwrap_or_default(), |_| ()),
        Mode::Install => {
            let old = work::installed();
            if old.as_ref().is_some_and(|(_, v)| work::order(v) > work::order(env!("CARGO_PKG_VERSION"))) {
                return 3;
            }
            let dir = work::install_dir();
            work::install(&dir, old.is_none(), old.is_none(), 0, |_| ())
        }
    };
    match done {
        Ok(_) => 0,
        Err(e) if e == work::BUSY => 2,
        Err(_) => 1,
    }
}

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let has = |n: &str| args.iter().position(|a| a == n);
    let mode = if has("--uninstall").is_some() { Mode::Remove } else if has("--update").is_some() { Mode::Update } else { Mode::Install };
    let silent = args.iter().any(|a| a.eq_ignore_ascii_case("--silent") || a.eq_ignore_ascii_case("/S"));
    work::tidy();
    if silent {
        std::process::exit(run_silent(mode, has("--update").and_then(|i| args.get(i + 1)).map(PathBuf::from)));
    }
    if mode == Mode::Remove && work::move_to_temp() {
        return;
    }
    let target = has("--update").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let lang = [target.as_ref().and_then(|t| Some(t.parent()?.join("data"))), Some(work::data())]
        .into_iter()
        .flatten()
        .find_map(|d| std::fs::read_to_string(d.join("pengaturan.json")).ok())
        .and_then(|t| t.split("\"lang\":").nth(1)?.trim_start().chars().next()?.to_digit(10))
        .unwrap_or(0) as usize;
    lang::set(lang);
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        startup();
        let inst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let class = w!("LevserSetup");
        RegisterClassW(&WNDCLASSW {
            hInstance: inst,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default(),
            lpszClassName: class,
            lpfnWndProc: Some(proc),
            style: CS_DROPSHADOW,
            ..Default::default()
        });
        let dpi = GetDpiForSystem() as i32;
        let (w, h) = (W * dpi / 96, H * dpi / 96);
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let title = HSTRING::from(tr("Setup Levser Browser"));
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_APPWINDOW, class, &title, WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
            (sw - w) / 2, (sh - h) / 2, w, h, None, None, Some(inst), None,
        ) else { return };
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const _, 4);
        let (tx, rx) = channel();
        let found = if mode == Mode::Install { work::installed() } else { None };
        let old = found.as_ref().map(|(_, v)| (v.clone(), work::order(v).cmp(&work::order(env!("CARGO_PKG_VERSION")))));
        let exe = found.map(|f| f.0);
        let dest = work::install_dir();
        let shortcuts = mode == Mode::Install && old.is_none();
        let f = |px: i32, weight: i32, icon: bool| Font::new(px * dpi / 96, weight, icon);
        S.set(Some(Setup {
            hwnd, dpi, mode, step: Step::Welcome, target, dest, lang, accepted: true,
            opts: [shortcuts, shortcuts, true],
            goal: 0.0, shown: 0.0, end: None, exe, old, rx, tx,
            hits: vec![], hover: None,
            h1: f(19, 600, false), h2: f(15, 600, false), bold: f(13, 600, false), ui: f(13, 400, false), small: f(12, 400, false), icon: f(10, 400, true),
        }));
        if mode == Mode::Update {
            with(|s| s.start_work());
        }
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        S.set(None);
    }
}
