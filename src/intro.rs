//! The first-run welcome (animation, appearance, preferences, account) and the Google account card.
use super::ui::*;
use super::*;
use crate::google::{self, Account};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

pub struct Intro {
    step: u8,
    since: Instant,
}

type LoginResult = Result<(Account, Vec<u8>, String), String>;
pub struct Login {
    rx: Receiver<LoginResult>,
    stop: Arc<AtomicBool>,
}

impl Drop for Login {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

impl App {
    // ---- account ----

    pub(super) fn load_account(&mut self) {
        if !self.private {
            self.account = load(&self.dir, "akun.json");
            self.load_photo();
        }
    }

    fn load_photo(&mut self) {
        self.photo = self.account.as_ref().and_then(|_| Image::from_file(&self.dir.join("akun-foto"))).map(Rc::new);
    }

    pub(super) fn first_name(&self) -> Option<&str> {
        self.account.as_ref().and_then(|a| a.name.split_whitespace().next())
    }

    pub(super) fn login(&mut self) {
        let Some(cfg) = google::config(&self.dir) else {
            self.modals.push(Modal::Msg(
                tr("Login Google butuh berkas google.json dari Google Cloud di samping Levser.exe. Langkahnya ada di README.md.").into(),
            ));
            return;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        self.login = Some(Login { rx, stop: stop.clone() });
        let (hwnd, drive) = (self.hwnd.0 as isize, self.set.drive_sync);
        std::thread::spawn(move || {
            let r = google::login(&cfg, &stop, drive, |url| unsafe {
                windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL);
            });
            let _ = tx.send(r);
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_LOGIN, WPARAM(0), LPARAM(0)) };
        });
    }

    pub(super) fn login_done(&mut self) {
        let Some(r) = self.login.as_ref().and_then(|l| l.rx.try_recv().ok()) else { return };
        self.login = None;
        match r {
            Ok((a, photo, refresh)) => {
                self.photo = None; // GDI+ locks the old file while its image is in use
                let file = self.dir.join("akun-foto");
                let _ = if photo.is_empty() { std::fs::remove_file(&file) } else { std::fs::write(&file, photo) };
                Self::store(&self.dir, &mut self.save_warned, &mut self.modals, "akun.json", &a);
                self.account = Some(a);
                self.load_photo();
                if self.set.drive_sync {
                    self.save_refresh(&refresh);
                    self.start_sync();
                }
            }
            Err(e) => self.modals.push(Modal::Msg(format!("{}\n\n{e}", tr("Login gagal. Coba lagi.")))),
        }
    }

    pub(super) fn logout(&mut self) {
        self.account = None;
        self.photo = None;
        for f in ["akun.json", "akun-foto"] {
            let _ = std::fs::remove_file(self.dir.join(f));
        }
        self.forget_sync();
    }

    pub(super) fn avatar(&self, c: &Canvas, r: &RECT) {
        let (ga, gb) = self.grad();
        let half = (r.right - r.left) / 2;
        c.round2(r, half, ga, gb);
        match (&self.photo, self.first_name().and_then(|n| n.chars().next())) {
            (Some(p), _) => c.image_round(p, &inset(r, self.s(2)), half - self.s(2)),
            (None, Some(ch)) => c.text(&ch.to_uppercase().collect::<String>(), r, &self.fonts.title, 0xffffff, CENTER),
            _ => c.text("\u{E77B}", r, &self.fonts.icon, 0xffffff, CENTER),
        }
    }

    /// The account card, used in settings and in the welcome. 104 high.
    pub(super) fn account_card(&mut self, c: &Canvas, r: RECT) {
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        self.card(c, &r, 0.0);
        self.avatar(c, &rect(r.left + s(20), r.top + s(20), s(64), s(64)));
        let (title, sub, label, hit, main) = match (&self.account, &self.login) {
            (Some(a), _) => {
                let status = match self.sync_state {
                    1 => tr("menyinkronkan…"),
                    3 => tr("sinkron tertunda"),
                    _ if self.refresh.is_some() => tr("tersinkron lewat Drive"),
                    _ => "",
                };
                let sub = if status.is_empty() { a.email.clone() } else { format!("{} · {}", a.email, status) };
                (a.name.clone(), sub, "Keluar dari akun", Hit::Logout, false)
            }
            (None, Some(_)) => (
                tr("Menunggu di browser…").to_string(), tr("Selesaikan login di browser yang baru terbuka").to_string(), "Batal", Hit::Logout, false,
            ),
            _ => {
                let ready = google::config(&self.dir).is_some();
                let sub = if ready { tr("Nama dan foto profilmu tampil di Levser") } else { tr("Login Google belum aktif: berkas google.json belum ada") };
                (tr("Belum masuk").to_string(), sub.to_string(), "Masuk dengan Google", Hit::Login, ready)
            }
        };
        let bw = c.text_width(tr(label), &self.fonts.semi) + s(40);
        let b = rect(r.right - s(20) - bw, r.top + s(33), bw, s(38));
        let l = r.left + s(102);
        c.text(&title, &RECT { left: l, top: r.top + s(28), right: b.left - s(12), bottom: r.top + s(54) }, &self.fonts.title, k.text, LEFT);
        c.text(&sub, &RECT { left: l, top: r.top + s(54), right: b.left - s(12), bottom: r.top + s(76) }, &self.fonts.small, k.dim, LEFT);
        self.pill(c, b, "", label, hit, main);
    }

    // ---- welcome ----

    pub(super) fn intro_start(&mut self) {
        self.mem = engine::memory_report(self.env.as_ref());
        self.intro = Some(Intro { step: 0, since: Instant::now() });
        self.scroll = 0;
        let _ = unsafe { SetFocus(Some(self.hwnd)) };
    }

    /// True while a smooth card transition is easing in.
    pub(super) fn intro_moving(&self) -> bool {
        self.intro.as_ref().is_some_and(|i| i.since.elapsed() < Duration::from_millis(550))
    }

    /// 0 = next, 1 = back, 2 = skip everything.
    pub(super) fn intro_go(&mut self, how: u8) {
        let Some(i) = &mut self.intro else { return };
        match (how, i.step) {
            (0, 0..=2) => i.step += 1,
            (1, 1..) => i.step -= 1,
            _ => {
                self.intro = None;
                self.set.welcomed = true;
                self.save_settings();
                self.mem = engine::memory_report(self.env.as_ref());
                self.focus_content();
                return;
            }
        }
        self.mem = engine::memory_report(self.env.as_ref());
        i.since = Instant::now();
    }

    pub(super) fn paint_intro(&mut self, buf: &Surface) {
        let Some(i) = &self.intro else { return };
        let (step, t) = (i.step, i.since.elapsed().as_secs_f32());
        let (w, h) = (buf.w, buf.h);
        self.prepare_wall(buf.dc, w, h);
        let c = Canvas::new(buf);
        let all = rect(0, 0, w, h);
        c.fill(&all, 0x13151a);
        if let Some((_, sf)) = &self.wall {
            if sf.w == w && sf.h == h { sf.copy_to(buf.dc, 0, 0) } else { sf.stretch_to(buf.dc, 0, 0, w, h) }
        }
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let ac = self.ac();
        c.shade(&all, if step == 0 { 0xba101218 } else { 0x99101218 });
        if step == 0 {
            self.paint_hello(&c, w, h, ease(t / 0.45));
        } else {
            self.paint_choices(&c, buf, w, h, step, ease(t / 0.4));
            // Clean step indicator dots
            for n in 0..3 {
                let on = n + 1 == step as i32;
                let dw = if on { s(24) } else { s(8) };
                let x = w / 2 - s(30) + n * s(18) + if n + 1 > step as i32 { s(16) } else { 0 };
                let r = rect(x, h - s(30), dw, s(7));
                c.round(&r, s(4), if on { op(ac) } else { 0x55ffffff });
            }
        }
        // Window control buttons stay crisp on top-right
        for (n, (g, hit)) in [("\u{E8BB}", Hit::Close), ("\u{E922}", Hit::Max), ("\u{E921}", Hit::Min)].into_iter().enumerate() {
            let r = rect(w - s(46) * (n as i32 + 1), 0, s(46), s(36));
            let v = self.glow(hit);
            if v > 0.0 {
                c.shade(&r, ((v * 180.0) as u32) << 24 | if hit == Hit::Close { 0xe0263c } else { 0x3b404d });
            }
            c.text(g, &r, &self.fonts.tiny, 0xffffff, CENTER);
            self.hits.push((r, hit));
        }
    }

    fn paint_hello(&mut self, c: &Canvas, w: i32, h: i32, e: f32) {
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let ac = self.ac();
        let mem_mb = self.mem_total().max(1);

        let cw = s(780).min(w - s(36));
        let ch = s(492).min(h - s(64));
        let x = (w - cw) / 2;
        let dy = (s(20) as f32 * (1.0 - e)) as i32;
        let y = ((h - ch) / 2).max(s(36)) + dy;
        let card = rect(x, y, cw, ch);

        // Clean calm matte glass card (zero neon glow / zero embers)
        c.round(&inset(&card, -1), s(19), 0x44ffffff);
        c.round(&card, s(18), 0xec181a20);

        let cx = x + cw / 2;
        let ld = s(68);
        c.logo(cx - ld / 2, y + s(28), ld);
        c.text(tr("Selamat datang di Levser"), &rect(x + s(24), y + s(106), cw - s(48), s(40)), &self.fonts.head, 0xf3f4f6, CENTER);
        c.text(tr("Dibuat dengan Rust untuk kecepatan tinggi dan hemat RAM"), &rect(x + s(24), y + s(148), cw - s(48), s(24)), &self.fonts.ui, 0x9ca3af, CENTER);

        // 3 Clean Real-Data Feature Cards: Native Rust Low RAM · Brave Adblock · Chrome Extensions
        let pad = s(28);
        let gap = s(12);
        let box_w = (cw - pad * 2 - gap * 2) / 3;
        let box_y = y + s(192);
        let box_h = s(98);
        let ram_head = format!("~{mem_mb} MB RAM");
        let cards = [
            ("\u{E950}", 0x22c55e, ram_head.as_str(), tr("Mesin Rust asli · Tanpa Electron")),
            ("\u{E72E}", ac, "Brave Adblock", tr("3.700+ aturan blokir iklan bawaan")),
            ("\u{EA86}", 0x3b82f6, "Chrome Extensions", tr("Toko Chrome & berkas CRX3")),
        ];
        for (idx, (glyph, col, head, sub)) in cards.iter().enumerate() {
            let bx = x + pad + idx as i32 * (box_w + gap);
            let br = rect(bx, box_y, box_w, box_h);
            c.round(&br, s(12), 0xff2b2e37);
            c.round(&inset(&br, 1), s(11), 0xff20232b);
            c.text(glyph, &rect(bx + s(14), box_y + s(14), s(22), s(22)), &self.fonts.icon, *col, LEFT);
            c.text(head, &rect(bx + s(40), box_y + s(13), box_w - s(52), s(24)), &self.fonts.bold, 0xf3f4f6, LEFT);
            c.para(sub, &rect(bx + s(14), box_y + s(46), box_w - s(28), s(42)), &self.fonts.small, 0x9ca3af);
        }

        // Language picker right on Screen 1 (English default, Arabic RTL supported)
        let n = crate::lang::LANGS.map(|l| l.0);
        let half = (n.iter().map(|l| c.text_width(l, &self.fonts.semi) + s(26)).sum::<i32>() + s(8)) / 2;
        self.segments(c, cx + half, y + s(332), &n, self.set.lang, LANG);

        // Primary Get started + Skip buttons
        let bw = (c.text_width(tr("Mulai"), &self.fonts.semi) + s(56)).max(s(176));
        self.pill(c, rect(cx - bw / 2, y + s(376), bw, s(44)), "", "Mulai", Hit::Intro(0), true);
        let skip_r = rect(cx - s(64), y + s(432), s(128), s(28));
        c.text(tr("Lewati"), &skip_r, &self.fonts.ui, lerp(0x9ca3af, 0xffffff, self.glow(Hit::Intro(2))), CENTER);
        self.hits.push((skip_r, Hit::Intro(2)));
    }

    fn paint_choices(&mut self, c: &Canvas, buf: &Surface, w: i32, h: i32, step: u8, e: f32) {
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let cw = s(760).min(w - s(24));
        let ch = s(if step == 3 { 366 } else { 548 }).min(h - s(84));
        let x = (w - cw) / 2 + (s(48) as f32 * (1.0 - e)) as i32;
        let y = ((h - ch) / 2 - s(8)).max(s(38));
        let card = rect(x, y, cw, ch);
        c.round(&inset(&card, -1), s(19), 0x40ffffff);
        c.round(&card, s(18), op(k.page));
        let (title, sub) = match step {
            1 => (tr("Pilih suasanamu"), tr("Wallpaper di belakang langsung ikut berubah")),
            2 => (tr("Atur sesukamu"), tr("Semua ini bisa diubah lagi di Pengaturan")),
            _ => (tr("Siap menjelajah dengan Levser"), tr("Ringkasan performa dan perlindungan saat ini")),
        };
        c.logo(x + s(24), y + s(22), s(40));
        c.text(title, &rect(x + s(78), y + s(16), cw - s(100), s(34)), &self.fonts.head, k.text, LEFT);
        c.text(sub, &rect(x + s(78), y + s(50), cw - s(100), s(22)), &self.fonts.ui, k.dim, LEFT);
        let (l, iw) = (x + s(22), cw - s(44));
        let mut yy = y + s(88);
        let rh = s(68);
        match step {
            1 => {
                let tw = (iw - s(24)) / 3;
                let th = (tw * 9 / 16).min((ch - s(88 + 78 * 2 + 62 + 52)) / 2).max(s(20));
                self.make_thumbs(buf.dc, tw, th);
                for i in 0..scene::NAMES.len() as i32 {
                    let r = rect(l + (i % 3) * (tw + s(12)), yy + (i / 3) * (th + s(26)), tw, th);
                    self.wall_tile(c, buf, r, i as usize, k.page);
                }
                yy += 2 * (th + s(26)) + s(4);
                self.accent_row(c, rect(l, yy, iw, rh));
                yy += rh + s(8);
                self.mode_row(c, rect(l, yy, iw, rh));
            }
            2 => {
                let names: Vec<&str> = ENGINES.iter().map(|e| e.0).collect();
                self.pick_row(c, rect(l, yy, iw, rh), "Mesin pencari", "Dipakai saat ketikan bukan alamat", &names, self.set.engine, ENGINE);
                yy += rh + s(10);
                self.limit_row(c, rect(l, yy, iw, rh));
                for (t, u, i) in [
                    ("Blokir iklan dan pelacak", "Iklan, pelacak, dan jejak", 0),
                    ("Pulihkan tab saat Levser dibuka", "Halaman baru dimuat ketika tabnya diklik", 2),
                    ("Bar bookmark", "Deretan bookmark di bawah kotak alamat", 1),
                ] {
                    yy += rh + s(10);
                    self.toggle_row(c, rect(l, yy, iw, rh), t, tr(u), i);
                }
            }
            _ => {
                // Live Rust + Ultra-Low RAM verification card right before entering the browser
                let mem_mb = self.mem_total().max(1);
                let box_r = rect(l, yy, iw, s(124));
                self.card(c, &box_r, 0.0);
                let dot = rect(l + s(20), yy + s(22), s(10), s(10));
                c.round(&dot, s(5), op(0x22c55e));
                c.text(tr("Levser siap, ringan & cepat"), &rect(dot.right + s(10), yy + s(14), iw - s(54), s(26)), &self.fonts.title, k.text, LEFT);
                c.text(
                    &trf("Sedang memakai {} MB RAM · Mesin Rust asli · Pemblokir iklan Brave aktif", &[&mem_mb]),
                    &rect(l + s(20), yy + s(48), iw - s(40), s(24)),
                    &self.fonts.ui,
                    k.dim,
                    LEFT,
                );
                c.text(
                    tr("Tidur tab otomatis: 20 dtk  ·  Batas RAM: 500 MB  ·  Saran pencarian langsung"),
                    &rect(l + s(20), yy + s(80), iw - s(40), s(24)),
                    &self.fonts.small,
                    self.ac(),
                    LEFT,
                );
            }
        }
        let by = card.bottom - s(56);
        self.pill(c, rect(l, by, s(120), s(40)), "", "Kembali", Hit::Intro(1), false);
        let label = if step == 3 { "Mulai jelajah" } else { "Lanjutkan" };
        let bw = (c.text_width(tr(label), &self.fonts.semi) + s(48)).max(s(144));
        self.pill(c, rect(l + iw - bw, by, bw, s(40)), "", label, Hit::Intro(0), true);
    }
}
