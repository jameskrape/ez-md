//! How colours read for people (R-L2): colour vision deficiency simulation, so
//! palettes can be checked for colours that collapse into each other, and the
//! APCA lightness contrast the themes brief holds small light-on-dark text to.
//! CVD: Machado, Oliveira and Fernandes (2009), severity 1.0, in linear RGB.

use crate::theme::{Palette, contrast};
use eframe::egui::Color32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cvd {
    Protan,
    Deutan,
    Tritan,
}

/// `c` as seen with full dichromacy of kind `k`.
pub fn simulate(c: Color32, k: Cvd) -> Color32 {
    let m: [[f32; 3]; 3] = match k {
        Cvd::Protan => [
            [0.152_286, 1.052_583, -0.204_868],
            [0.114_503, 0.786_281, 0.099_216],
            [-0.003_882, -0.048_116, 1.051_998],
        ],
        Cvd::Deutan => [
            [0.367_322, 0.860_646, -0.227_968],
            [0.280_085, 0.672_501, 0.047_413],
            [-0.011_820, 0.042_940, 0.968_881],
        ],
        Cvd::Tritan => [
            [1.255_528, -0.076_749, -0.178_779],
            [-0.078_411, 0.930_809, 0.147_602],
            [0.004_733, 0.691_367, 0.303_900],
        ],
    };
    let l = linear(c);
    let out: Vec<u8> = m
        .iter()
        .map(|row| encode(row[0] * l[0] + row[1] * l[1] + row[2] * l[2]))
        .collect();
    Color32::from_rgb(out[0], out[1], out[2])
}

fn linear(c: Color32) -> [f32; 3] {
    let f = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.040_45 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    [f(c.r()), f(c.g()), f(c.b())]
}

fn encode(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

fn lab(c: Color32) -> [f32; 3] {
    let [r, g, b] = linear(c);
    let x = (0.412_456_4 * r + 0.357_576_1 * g + 0.180_437_5 * b) / 0.950_47;
    let y = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175 * b;
    let z = (0.019_333_9 * r + 0.119_192 * g + 0.950_304_1 * b) / 1.088_83;
    let f = |t: f32| {
        if t > 0.008_856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// CIEDE2000 colour difference (D65). Under 10 is hard to tell apart at text
/// sizes, under 5 a collision (docs/research/inclusive-reading.md).
pub fn delta_e(a: Color32, b: Color32) -> f32 {
    de2000(lab(a), lab(b))
}

/// CIEDE2000 between two CIELAB colours (Sharma, Wu and Dalal 2005).
fn de2000(p: [f32; 3], q: [f32; 3]) -> f32 {
    let deg = |r: f32| r.to_degrees();
    let rad = |d: f32| d.to_radians();
    let c1 = p[1].hypot(p[2]);
    let c2 = q[1].hypot(q[2]);
    let cb7 = ((c1 + c2) / 2.0).powi(7);
    let g = 0.5 * (1.0 - (cb7 / (cb7 + 25f32.powi(7))).sqrt());
    let (a1, a2) = (p[1] * (1.0 + g), q[1] * (1.0 + g));
    let (c1, c2) = (a1.hypot(p[2]), a2.hypot(q[2]));
    let hue = |b: f32, a: f32| {
        if a == 0.0 && b == 0.0 {
            0.0
        } else {
            deg(b.atan2(a)).rem_euclid(360.0)
        }
    };
    let (h1, h2) = (hue(p[2], a1), hue(q[2], a2));
    let dl = q[0] - p[0];
    let dc = c2 - c1;
    let dh = if c1 * c2 == 0.0 {
        0.0
    } else if (h2 - h1).abs() <= 180.0 {
        h2 - h1
    } else if h2 - h1 > 180.0 {
        h2 - h1 - 360.0
    } else {
        h2 - h1 + 360.0
    };
    let dhh = 2.0 * (c1 * c2).sqrt() * rad(dh / 2.0).sin();
    let lb = (p[0] + q[0]) / 2.0;
    let cb = (c1 + c2) / 2.0;
    let hb = if c1 * c2 == 0.0 {
        h1 + h2
    } else if (h1 - h2).abs() <= 180.0 {
        (h1 + h2) / 2.0
    } else if h1 + h2 < 360.0 {
        (h1 + h2 + 360.0) / 2.0
    } else {
        (h1 + h2 - 360.0) / 2.0
    };
    let t = 1.0 - 0.17 * rad(hb - 30.0).cos()
        + 0.24 * rad(2.0 * hb).cos()
        + 0.32 * rad(3.0 * hb + 6.0).cos()
        - 0.20 * rad(4.0 * hb - 63.0).cos();
    let dtheta = 30.0 * (-((hb - 275.0) / 25.0).powi(2)).exp();
    let cb7 = cb.powi(7);
    let rc = 2.0 * (cb7 / (cb7 + 25f32.powi(7))).sqrt();
    let sl = 1.0 + 0.015 * (lb - 50.0).powi(2) / (20.0 + (lb - 50.0).powi(2)).sqrt();
    let sc = 1.0 + 0.045 * cb;
    let sh = 1.0 + 0.015 * cb * t;
    let rt = -(2.0 * rad(dtheta)).sin() * rc;

    ((dl / sl).powi(2) + (dc / sc).powi(2) + (dhh / sh).powi(2) + rt * (dc / sc) * (dhh / sh))
        .sqrt()
}

/// Every text colour on the surface it is drawn on, by plain name.
fn pairs(p: &Palette) -> [(&'static str, crate::theme::Hex, crate::theme::Hex); 17] {
    let s = &p.syntax;
    [
        ("text", p.ink, p.page),
        ("muted text", p.muted, p.page),
        ("headings", s.heading, p.page),
        ("bold", s.strong, p.page),
        ("italic", s.emphasis, p.page),
        ("links", s.link, p.page),
        ("list markers", s.list, p.page),
        ("quotes", s.quote, p.page),
        ("markers", s.marker, p.page),
        ("errors", p.danger, p.page),
        ("code", s.code, p.code_bg),
        ("bar text", p.ink, p.bar),
        ("muted bar text", p.muted, p.bar),
        ("inactive tabs", p.tab_inactive, p.bar),
        ("errors on the bar", p.danger, p.bar),
        ("selected text", p.ink, p.selection),
        ("selected links", s.link, p.selection),
    ]
}

/// The contrast of every text colour on its surface for normal vision, as
/// `check` measures it (R-T1d: the figures beside a rendered page).
pub fn ratios(p: &Palette) -> Vec<(&'static str, f32)> {
    (pairs(p).into_iter())
        .map(|(what, fg, bg)| (what, contrast(fg.0, bg.0)))
        .collect()
}

/// Where a palette fails for normal vision or any simulated deficiency
/// (docs/research/inclusive-reading.md, "Colour vision"): text under 4.5:1 on
/// the surface it is drawn on, or a selection too close to the page or the
/// code surface (CIEDE2000 under 10) to see. Empty when it passes.
pub fn check(p: &Palette) -> Vec<String> {
    let text = pairs(p);
    let seen = [
        None,
        Some(Cvd::Protan),
        Some(Cvd::Deutan),
        Some(Cvd::Tritan),
    ];
    let sim = |c: crate::theme::Hex, k: Option<Cvd>| k.map_or(c.0, |k| simulate(c.0, k));
    let name = |k: Option<Cvd>| match k {
        None => "normal vision",
        Some(Cvd::Protan) => "protanopia",
        Some(Cvd::Deutan) => "deuteranopia",
        Some(Cvd::Tritan) => "tritanopia",
    };
    // One line per pair: the worst value and everyone it fails for.
    let report = |what: String, values: Vec<(Option<Cvd>, f32)>, fails: &dyn Fn(f32) -> bool| {
        let bad: Vec<_> = values.into_iter().filter(|(_, v)| fails(*v)).collect();
        let worst = bad.iter().map(|(_, v)| *v).reduce(f32::min)?;
        let who: Vec<_> = bad.iter().map(|(k, _)| name(*k)).collect();
        Some((what, worst, who.join(", ")))
    };
    // Rounded down, so a figure under its limit never prints as the limit (AE-18).
    let down = |x: f32| (x * 10.0).floor() / 10.0;
    let mut out = Vec::new();
    for (what, fg, bg) in text {
        let v = seen.map(|k| (k, contrast(sim(fg, k), sim(bg, k)))).to_vec();
        if let Some((what, r, who)) = report(what.into(), v, &|r| r < 4.5) {
            let r = down(r);
            out.push(format!("{what}: {r:.1}:1 at worst, under 4.5:1 ({who})"));
        }
    }
    for (what, bg) in [("page", p.page), ("code surface", p.code_bg)] {
        let v = seen
            .map(|k| (k, delta_e(sim(p.selection, k), sim(bg, k))))
            .to_vec();
        if let Some((what, d, who)) = report(what.into(), v, &|d| d < 10.0) {
            let d = down(d);
            out.push(format!(
                "the selection is {d:.1} from the {what} at worst, under 10 ({who})"
            ));
        }
    }
    out
}

/// APCA lightness contrast Lc of `text` on `bg`, absolute value, 0 to about
/// 108 (APCA 0.0.98G constants; the themes brief, `docs/research/themes-and-contrast.md`).
#[cfg(test)] // Tests only: no APCA code ships (R-Q2).
pub fn apca(text: Color32, bg: Color32) -> f32 {
    let y = |c: Color32| {
        let ch = |v: u8| (v as f32 / 255.0).powf(2.4);
        let y = 0.212_672_9 * ch(c.r()) + 0.715_152_2 * ch(c.g()) + 0.072_175 * ch(c.b());
        // Soft clamp near black.
        if y < 0.022 {
            y + (0.022 - y).powf(1.414)
        } else {
            y
        }
    };
    let (yt, yb) = (y(text), y(bg));
    if (yb - yt).abs() < 0.000_5 {
        return 0.0;
    }
    let lc = if yb > yt {
        // Dark text on a light background.
        let s = (yb.powf(0.56) - yt.powf(0.57)) * 1.14;
        if s < 0.1 { 0.0 } else { s - 0.027 }
    } else {
        let s = (yb.powf(0.65) - yt.powf(0.62)) * 1.14;
        if s > -0.1 { 0.0 } else { s + 0.027 }
    };
    (lc * 100.0).abs()
}
#[cfg(test)]
mod tests {
    use super::*;

    /// Drive test AE-18: a finding never prints a figure at or over its
    /// limit ("10 ... under 10"): selections a little nearer the page each
    /// step, every printed distance under 10.
    #[test]
    fn a_finding_prints_a_figure_under_its_limit() {
        let mut lines = 0;
        for k in 1..80u8 {
            let mut p = crate::theme::LIGHT;
            let c = p.page.0;
            p.selection.0 = Color32::from_rgb(c.r(), c.g().saturating_sub(k), c.b());
            for line in check(&p).iter().filter(|l| l.contains("selection is")) {
                lines += 1;
                let d: f32 = line["the selection is ".len()..]
                    .split(' ')
                    .next()
                    .and_then(|n| n.parse().ok())
                    .unwrap();
                assert!(d < 10.0, "{line}");
            }
        }
        assert!(lines > 0, "no finding to read");
    }

    /// Drive a11y R3-13: a contrast finding reads as plain English for a
    /// singular role ("text", "bar text"), never "text are".
    #[test]
    fn a_contrast_finding_reads_for_any_role() {
        let mut p = crate::theme::LIGHT;
        p.ink.0 = Color32::from_rgb(0x99, 0x99, 0x99);
        let found = check(&p);
        let text = found
            .iter()
            .find(|l| l.starts_with("text"))
            .expect("no finding for text");
        assert!(!text.contains(" are "), "{text}");
        assert!(text.starts_with("text: 2.7:1 at worst"), "{text}");
    }

    #[test]
    fn red_and_green_collapse_for_deutans_but_not_for_normal_vision() {
        let (red, green) = (
            Color32::from_rgb(0xD0, 0x30, 0x30),
            Color32::from_rgb(0x30, 0xA0, 0x30),
        );
        assert!(delta_e(red, green) > 60.0, "{}", delta_e(red, green));
        let d = delta_e(simulate(red, Cvd::Deutan), simulate(green, Cvd::Deutan));
        assert!(d < 25.0, "deutan red vs green {d}");
        // Greys stay greys under every simulation.
        for k in [Cvd::Protan, Cvd::Deutan, Cvd::Tritan] {
            let g = simulate(Color32::from_rgb(128, 128, 128), k);
            assert!(
                delta_e(g, Color32::from_rgb(128, 128, 128)) < 1.5,
                "{k:?} {g:?}"
            );
        }
        // Blue and yellow collapse toward each other for tritans more than for deutans.
        let (blue, yellow) = (
            Color32::from_rgb(0x30, 0x60, 0xD0),
            Color32::from_rgb(0x90, 0xA0, 0x30),
        );
        let t = delta_e(simulate(blue, Cvd::Tritan), simulate(yellow, Cvd::Tritan));
        let dd = delta_e(simulate(blue, Cvd::Deutan), simulate(yellow, Cvd::Deutan));
        assert!(t < dd, "tritan {t} deutan {dd}");
    }

    #[test]
    fn ciede2000_matches_the_published_test_pairs() {
        // Sharma, Wu and Dalal 2005, pairs 1, 7, 17 and 25.
        for (p, q, want) in [
            ([50.0, 2.6772, -79.7751], [50.0, 0.0, -82.7485], 2.0425),
            ([50.0, 0.0, 0.0], [50.0, -1.0, 2.0], 2.3669),
            ([50.0, 2.5, 0.0], [73.0, 25.0, -18.0], 27.1492),
            (
                [60.2574, -34.0099, 36.2677],
                [60.4626, -34.1751, 39.4387],
                1.2644,
            ),
        ] {
            let got = de2000(p, q);
            assert!((got - want).abs() < 0.001, "{p:?} {q:?}: {got} not {want}");
        }
    }

    #[test]
    fn built_in_themes_pass_the_colour_vision_check() {
        use crate::theme::ThemeKind;
        for k in ThemeKind::ALL {
            let found = check(&k.palette());
            // Dracula's red and its selection are canonical (R-F31). The brief
            // allows accepting them: errors carry a dot, and selection is ink on
            // a lighter surface. Nothing else may fail.
            let found: Vec<_> = if k == ThemeKind::Dracula {
                found
                    .into_iter()
                    .filter(|f| !f.starts_with("errors") && !f.starts_with("the selection"))
                    .collect()
            } else {
                found
            };
            assert!(found.is_empty(), "{k:?}: {found:#?}");
        }
    }

    #[test]
    fn sample_themes_pass_the_colour_vision_check() {
        // Agents copy the samples, so they model a clean result.
        let lib = crate::config::themes::Library::default();
        for f in ["paper", "night-owl", "forest"] {
            let p = format!("samples/themes/{f}.json");
            let (_, pal) = lib.candidate(std::path::Path::new(&p)).unwrap();
            let found = check(&pal);
            assert!(found.is_empty(), "{f}: {found:#?}");
        }
    }
    #[test]
    fn apca_matches_the_reference_values_and_the_brief() {
        let (k, w) = (Color32::BLACK, Color32::WHITE);
        assert!((apca(k, w) - 106.04).abs() < 0.1, "{}", apca(k, w));
        assert!((apca(w, k) - 107.88).abs() < 0.1, "{}", apca(w, k));
        // The brief and R-Q2: the old Dracula muted was Lc 43 on page; #B1BAE0 is Lc 62.
        let page = crate::theme::DRACULA.page.0;
        let lc = |hex: u32| apca(crate::theme::hex(hex).0, page);
        assert!((lc(0x8B96C4) - 43.0).abs() < 1.0, "{}", lc(0x8B96C4));
        assert!((lc(0xB1BAE0) - 62.0).abs() < 1.0, "{}", lc(0xB1BAE0));
    }
}
