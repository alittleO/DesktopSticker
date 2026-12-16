use crate::{
    bitmap::{Canvas, Surface},
    wide,
};
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::GdiPlus::*;

pub const CARD: (i32, i32) = (338, 326);
pub const OPEN: u32 = 1;
pub const NEW: u32 = 2;
pub const SIZE: u32 = 3;
pub const RESET: u32 = 4;
pub const REMOVE: u32 = 5;
pub const QUIT: u32 = 6;
pub const MENU: u32 = 7;
pub const PLUS: u32 = 8;
pub const MINUS: u32 = 9;
const INK: u32 = 0xff163345;
const WHITE: u32 = 0xffffffff;

impl Canvas {
    fn brush(&self, color: u32, draw: impl FnOnce(*mut GpBrush)) {
        unsafe {
            let mut b = null_mut();
            if GdipCreateSolidFill(color, &mut b) == 0 {
                draw(b.cast());
                GdipDeleteBrush(b.cast());
            }
        }
    }
    fn line(&self, x: f32, y: f32, x2: f32, y2: f32, size: f32, color: u32) {
        unsafe {
            let mut pen = null_mut();
            if GdipCreatePen1(color, size, UnitPixel, &mut pen) == 0 {
                GdipSetPenStartCap(pen, LineCapRound);
                GdipSetPenEndCap(pen, LineCapRound);
                GdipDrawLine(self.g, pen, x, y, x2, y2);
                GdipDeletePen(pen);
            }
        }
    }
    fn oval(&self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        self.brush(color, |b| unsafe {
            GdipFillEllipse(self.g, b, x, y, w, h);
        });
    }
    fn poly(&self, points: &[(f32, f32)], color: u32) {
        let v: Vec<_> = points.iter().map(|&(x, y)| PointF { X: x, Y: y }).collect();
        self.brush(color, |b| unsafe {
            GdipFillPolygon(self.g, b, v.as_ptr(), v.len() as i32, FillModeWinding);
        });
    }
    fn rounded(&self, rect: [f32; 4], r: f32, draw: impl FnOnce(*mut GpPath)) {
        unsafe {
            let [x, y, w, h] = rect;
            let d = 2. * r;
            let mut path = null_mut();
            if GdipCreatePath(FillModeWinding, &mut path) != 0 {
                return;
            }
            for (a, b, start) in [
                (x, y, 180.),
                (x + w - d, y, 270.),
                (x + w - d, y + h - d, 0.),
                (x, y + h - d, 90.),
            ] {
                GdipAddPathArc(path, a, b, d, d, start, 90.);
            }
            GdipClosePathFigure(path);
            draw(path);
            GdipDeletePath(path);
        }
    }
    fn rect(&self, rect: [f32; 4], r: f32, color: u32) {
        self.rounded(rect, r, |path| {
            self.brush(color, |b| unsafe {
                GdipFillPath(self.g, b, path);
            })
        });
    }
    fn label(&self, area: [f32; 4], text: &str, size: f32, bold: bool, color: u32, center: bool) {
        unsafe {
            let [x, y, w, h] = area;
            let (mut family, mut font, mut fmt) = (null_mut(), null_mut(), null_mut());
            for name in ["Microsoft YaHei UI", "Microsoft YaHei", "Segoe UI"] {
                if GdipCreateFontFamilyFromName(wide(name).as_ptr(), null_mut(), &mut family) == 0 {
                    break;
                }
            }
            if family.is_null() {
                return;
            }
            if GdipCreateFont(
                family,
                size,
                if bold {
                    FontStyleBold
                } else {
                    FontStyleRegular
                },
                UnitPixel,
                &mut font,
            ) == 0
            {
                if GdipCreateStringFormat(StringFormatFlagsNoWrap, 0, &mut fmt) == 0 {
                    GdipSetStringFormatLineAlign(fmt, StringAlignmentCenter);
                    if center {
                        GdipSetStringFormatAlign(fmt, StringAlignmentCenter);
                    }
                    self.brush(color, |b| {
                        GdipDrawString(
                            self.g,
                            wide(text).as_ptr(),
                            -1,
                            font,
                            &RectF {
                                X: x,
                                Y: y,
                                Width: w,
                                Height: h,
                            },
                            fmt,
                            b,
                        );
                    });
                    GdipDeleteStringFormat(fmt);
                }
                GdipDeleteFont(font);
            }
            GdipDeleteFontFamily(family);
        }
    }
    fn dots(&self, x: f32, y: f32, color: u32) {
        for d in [-5., 0., 5.] {
            self.oval(x + d - 1.5, y - 1.5, 3., 3., color);
        }
    }
    fn plus(&self, x: f32, y: f32, color: u32) {
        self.line(x - 5., y, x + 5., y, 1.8, color);
        self.line(x, y - 5., x, y + 5., 1.8, color);
    }
    fn close(&self, x: f32, y: f32, color: u32) {
        self.line(x - 4., y - 4., x + 4., y + 4., 1.7, color);
        self.line(x - 4., y + 4., x + 4., y - 4., 1.7, color);
    }
    // 使用矢量路径绘制湖面与远山，不读取磁盘素材或启动网页渲染进程。
    fn landscape(&self) {
        unsafe {
            self.rounded([26., 62., 286., 118.], 14., |path| {
                let mut gradient = null_mut();
                let area = RectF {
                    X: 26.,
                    Y: 62.,
                    Width: 286.,
                    Height: 118.,
                };
                if GdipCreateLineBrushFromRect(
                    &area,
                    0xff92d6ef,
                    0xffffefd5,
                    LinearGradientModeVertical,
                    WrapModeTileFlipXY,
                    &mut gradient,
                ) == 0
                {
                    GdipFillPath(self.g, gradient.cast(), path);
                    GdipDeleteBrush(gradient.cast());
                }
                GdipSetClipPath(self.g, path, CombineModeReplace);
                self.oval(194., 71., 53., 53., 0x44fffcca);
                self.oval(201., 78., 39., 39., 0xffffc35a);
                for (x, y, w) in [
                    (51., 83., 36.),
                    (40., 89., 32.),
                    (231., 94., 36.),
                    (264., 85., 29.),
                ] {
                    self.rect([x, y, w, 3.], 1.5, 0xbfffffff);
                }
                self.poly(
                    &[
                        (20., 129.),
                        (68., 99.),
                        (90., 112.),
                        (143., 80.),
                        (184., 112.),
                        (199., 103.),
                        (223., 124.),
                        (264., 101.),
                        (320., 125.),
                        (320., 153.),
                        (20., 153.),
                    ],
                    0xff77aeca,
                );
                self.poly(
                    &[
                        (118., 95.),
                        (143., 80.),
                        (162., 95.),
                        (144., 90.),
                        (139., 95.),
                        (136., 91.),
                    ],
                    0xffe7f7fd,
                );
                self.poly(
                    &[(20., 119.), (80., 103.), (182., 144.), (24., 161.)],
                    0xff4097a9,
                );
                self.poly(
                    &[
                        (116., 144.),
                        (200., 117.),
                        (223., 126.),
                        (283., 96.),
                        (319., 106.),
                        (325., 144.),
                    ],
                    0xff3b879b,
                );
                self.poly(
                    &[
                        (20., 144.),
                        (25., 104.),
                        (77., 128.),
                        (97., 127.),
                        (140., 143.),
                        (164., 144.),
                    ],
                    0xff13727c,
                );
                self.poly(
                    &[
                        (162., 144.),
                        (251., 123.),
                        (263., 126.),
                        (318., 110.),
                        (315., 144.),
                    ],
                    0xff176678,
                );
                self.poly(
                    &[(20., 141.), (319., 141.), (319., 184.), (20., 184.)],
                    0xff78cfcd,
                );
                for (x, y, w) in [
                    (150., 145., 74.),
                    (191., 149., 37.),
                    (175., 155., 37.),
                    (131., 162., 27.),
                    (173., 170., 20.),
                    (73., 149., 29.),
                    (100., 157., 15.),
                    (233., 153., 35.),
                    (117., 173., 17.),
                ] {
                    self.line(x, y, x + w, y, 1.55, 0xb2efffeb);
                }
                self.poly(
                    &[(20., 144.), (77., 156.), (137., 181.), (20., 185.)],
                    0xff09515c,
                );
                self.poly(
                    &[(216., 181.), (270., 154.), (314., 146.), (320., 185.)],
                    0xff104855,
                );
                for (x, y, h) in [
                    (37., 149., 35.),
                    (49., 152., 46.),
                    (65., 156., 29.),
                    (78., 160., 20.),
                    (259., 164., 20.),
                    (275., 158., 35.),
                    (285., 155., 27.),
                    (301., 153., 44.),
                ] {
                    for i in 0..3 {
                        let t = i as f32;
                        let apex = y - h * (1. - t * 0.24);
                        let half = h * (0.125 + t * 0.048);
                        self.poly(
                            &[
                                (x, apex),
                                (x - half, apex + h * 0.57),
                                (x + half, apex + h * 0.57),
                            ],
                            0xff104855,
                        );
                    }
                }
                self.poly(&[(151., 154.), (164., 133.), (164., 154.)], WHITE);
                self.poly(&[(166., 138.), (173., 154.), (166., 154.)], 0xffffad45);
                self.poly(
                    &[(149., 156.), (176., 156.), (172., 160.), (154., 160.)],
                    INK,
                );
                for (x, y, r) in [(177., 88., 4.), (187., 81., 3.), (107., 99., 3.)] {
                    self.line(x - r, y, x, y + 2., 1.35, INK);
                    self.line(x, y + 2., x + r, y, 1.35, INK);
                }
                GdipResetClip(self.g);
            });
        }
    }
}

pub fn card(scale: f32, missing: bool, hot: u32) -> Option<Surface> {
    let mut pixels = Surface::new(
        (CARD.0 as f32 * scale).round() as i32,
        (CARD.1 as f32 * scale).round() as i32,
    )?;
    pixels.paint(|c| unsafe {
        GdipScaleWorldTransform(c.g, scale, scale, MatrixOrderPrepend);
        for i in (1..=10).rev() {
            let t = i as f32;
            c.rect(
                [12. - t, 14. - t, 314. + 2. * t, 300. + 2. * t],
                19. + t,
                0x07143247,
            );
        }
        c.rect([11., 9., 316., 302.], 20., 0xfffafdff);
        c.rect([26., 24., 23., 23.], 6., 0xff087c80);
        c.oval(30., 28., 5., 5., 0xffffd680);
        c.poly(
            &[(29., 42.), (35., 35.), (38., 38.), (41., 33.), (46., 42.)],
            WHITE,
        );
        c.label([55., 18., 130., 34.], "桌面贴图", 15., true, INK, false);
        for (id, x) in [(MENU, 267.), (QUIT, 299.)] {
            if hot == id {
                c.rect([x - 14., 21.5, 28., 28.], 8., 0xffe5eff4);
            }
        }
        c.dots(267., 35.5, 0xff4c6674);
        c.close(299., 35.5, 0xff4c6674);
        c.landscape();
        c.label(
            [20., 187., 298., 33.],
            if missing {
                "找不到原图"
            } else {
                "把图片贴到桌面"
            },
            19.,
            true,
            INK,
            true,
        );
        c.label(
            [18., 220., 302., 21.],
            if missing {
                "请重新选择图片，或拖入新图片"
            } else {
                "拖入图片，或从本机选择"
            },
            13.,
            false,
            0xff526e7d,
            true,
        );
        c.rect(
            [30., 254., 278., 40.],
            11.,
            if hot == OPEN { 0xff05676c } else { 0xff087c80 },
        );
        c.plus(129., 274., WHITE);
        c.label([140., 254., 78., 40.], "选择图片", 14., true, WHITE, true);
    });
    Some(pixels)
}

pub fn card_hit(x: f32, y: f32) -> u32 {
    match (x, y) {
        (253.0..=281.0, 20.0..=50.0) => MENU,
        (284.0..=314.0, 20.0..=50.0) => QUIT,
        (30.0..=308.0, 254.0..=294.0) | (26.0..=312.0, 62.0..=180.0) => OPEN,
        _ => 0,
    }
}

pub fn bar_width(w: i32, h: i32, scale: f32) -> i32 {
    if h < (42. * scale) as i32 {
        0
    } else if w >= (148. * scale) as i32 {
        4
    } else if w >= (46. * scale) as i32 {
        1
    } else {
        0
    }
}
pub fn toolbar_hit(w: i32, h: i32, scale: f32, x: i32, y: i32) -> u32 {
    let n = bar_width(w, h, scale);
    let dx = (w - x) as f32 / scale - 6.;
    let dy = y as f32 / scale;
    if !(6.0..=38.).contains(&dy) || dx < 0. || dx >= n as f32 * 32. {
        return 0;
    }
    [MENU, NEW, PLUS, MINUS][(dx / 32.) as usize]
}
pub fn toolbar(s: &mut Surface, scale: f32, hot: u32) {
    let n = bar_width(s.w, s.h, scale);
    if n == 0 {
        return;
    }
    let right = s.w as f32 / scale - 6.;
    s.paint(|c| unsafe {
        GdipScaleWorldTransform(c.g, scale, scale, MatrixOrderPrepend);
        let width = n as f32 * 32.;
        c.rect([right - width, 6., width, 32.], 12., 0xe4142d3e);
        for i in 0..n {
            let x = right - 16. - i as f32 * 32.;
            let action = [MENU, NEW, PLUS, MINUS][i as usize];
            if hot == action {
                c.rect([x - 13., 9., 26., 26.], 9., 0xff087c80);
            }
            match action {
                MENU => c.dots(x, 22., WHITE),
                NEW => {
                    c.line(x - 8., 18., x - 8., 28., 1.6, WHITE);
                    c.line(x - 8., 29., x + 3., 29., 1.6, WHITE);
                    c.rect([x - 5., 14., 14., 12.], 2.5, WHITE);
                    c.oval(x - 3., 16., 3., 3., INK);
                    c.poly(
                        &[
                            (x - 3., 24.),
                            (x, 21.),
                            (x + 2., 22.),
                            (x + 5., 18.),
                            (x + 7., 24.),
                        ],
                        INK,
                    );
                }
                PLUS => c.plus(x, 22., WHITE),
                _ => c.line(x - 5., 22., x + 5., 22., 1.8, WHITE),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn draw_toolbar() {
        let _session = crate::bitmap::GraphicsSession::start().unwrap();
        let mut surf = Surface::new(640, 300).unwrap();
        toolbar(&mut surf, 1.5, MENU);
        let data = surf.bytes();
        assert_eq!(data[3], 0);
        assert!(data[(33 * 640 + 607) * 4 + 3] > 200);
        assert_eq!(data[(90 * 640 + 607) * 4 + 3], 0);
    }
    #[test]
    fn buttons() {
        assert_eq!(card_hit(100., 270.), OPEN);
        assert_eq!(toolbar_hit(280, 300, 1.5, 250, 32), MENU);
        assert_eq!(toolbar_hit(32, 32, 1., 15, 18), 0);
    }
}
