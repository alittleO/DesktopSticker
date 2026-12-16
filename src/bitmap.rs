use crate::wide;
use std::{fs::File, io::BufReader, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Gdi::*, GdiPlus::*},
    UI::WindowsAndMessaging::*,
};

// GDI+ 的预乘透明度和分层窗口使用相同的 BGRA 字节顺序。
const PARGB: i32 = 0x000e200b;
const ARGB: i32 = 0x0026200a;

pub struct GraphicsSession(usize);
impl GraphicsSession {
    pub fn start() -> Option<Self> {
        let mut token = 0;
        let opts = GdiplusStartupInput {
            GdiplusVersion: 1,
            SuppressExternalCodecs: 1,
            ..Default::default()
        };
        (unsafe { GdiplusStartup(&mut token, &opts, null_mut()) } == 0).then(|| Self(token))
    }
}
impl Drop for GraphicsSession {
    fn drop(&mut self) {
        unsafe { GdiplusShutdown(self.0) }
    }
}

pub struct Canvas {
    pub g: *mut GpGraphics,
    image: *mut GpBitmap,
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteGraphics(self.g);
            GdipDisposeImage(self.image.cast());
        }
    }
}

pub struct Surface {
    pub w: i32,
    pub h: i32,
    pixels: *mut u8,
    bitmap: HBITMAP,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.bitmap);
        }
    }
}
impl Surface {
    pub fn new(w: i32, h: i32) -> Option<Self> {
        unsafe {
            if w < 1 || h < 1 || w as i64 * h as i64 > 16_777_216 {
                return None;
            }
            let mut info = BITMAPINFO::default();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            };
            let mut bits = null_mut();
            let bitmap =
                CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                return None;
            }
            let mut s = Self {
                w,
                h,
                pixels: bits.cast(),
                bitmap,
            };
            s.bytes().fill(0);
            Some(s)
        }
    }

    pub fn bytes(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.pixels, (self.w * self.h * 4) as usize) }
    }
    // 绘图上下文仅在绘制时存在，不能在释放像素缓冲区后使用。
    pub fn paint(&mut self, draw: impl FnOnce(&Canvas)) -> bool {
        unsafe {
            let mut img = null_mut();
            if GdipCreateBitmapFromScan0(self.w, self.h, self.w * 4, PARGB, self.pixels, &mut img)
                != 0
            {
                return false;
            }
            let mut g = null_mut();
            if GdipGetImageGraphicsContext(img.cast(), &mut g) != 0 {
                GdipDisposeImage(img.cast());
                return false;
            }
            let canvas = Canvas { g, image: img };
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetTextRenderingHint(g, TextRenderingHintAntiAliasGridFit);
            draw(&canvas);
            true
        }
    }
    pub fn show(&self, win: HWND, x: i32, y: i32) -> bool {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return false;
            }
            let previous = SelectObject(dc, self.bitmap);
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let ok = UpdateLayeredWindow(
                win,
                null_mut(),
                &POINT { x, y },
                &SIZE {
                    cx: self.w,
                    cy: self.h,
                },
                dc,
                &POINT::default(),
                0,
                &blend,
                ULW_ALPHA,
            );
            SelectObject(dc, previous);
            DeleteDC(dc);
            ok != 0
        }
    }
}

struct Original {
    bitmap: *mut GpBitmap,
    // WebP 的外部缓冲区必须比 GDI+ 图像存活得更久。
    _bytes: Vec<u8>,
}
impl Drop for Original {
    fn drop(&mut self) {
        unsafe {
            GdipDisposeImage(self.bitmap.cast());
        }
    }
}
impl Original {
    fn open(path: &str) -> Option<Self> {
        unsafe {
            let mut bitmap = null_mut();
            let mut bytes = vec![];
            if path.to_ascii_lowercase().ends_with(".webp") {
                let mut decoder =
                    image_webp::WebPDecoder::new(BufReader::new(File::open(path).ok()?)).ok()?;
                let (w, h) = decoder.dimensions();
                if !valid(w, h) {
                    return None;
                }
                decoder.set_memory_limit(192 * 1024 * 1024);
                let count = w as usize * h as usize;
                let len = decoder.output_buffer_size()?;
                if len != count * (if decoder.has_alpha() { 4 } else { 3 }) {
                    return None;
                }
                bytes.resize(count * 4, 0);
                decoder.read_image(&mut bytes[..len]).ok()?;
                if decoder.has_alpha() {
                    for c in bytes.chunks_exact_mut(4) {
                        c.swap(0, 2);
                    }
                } else {
                    // 从末尾原地扩展 RGB，避免同时持有两份完整解码数据。
                    for i in (0..count).rev() {
                        let rgb = [bytes[i * 3 + 2], bytes[i * 3 + 1], bytes[i * 3], 255];
                        bytes[i * 4..i * 4 + 4].copy_from_slice(&rgb);
                    }
                }
                if GdipCreateBitmapFromScan0(
                    w as i32,
                    h as i32,
                    w as i32 * 4,
                    ARGB,
                    bytes.as_ptr(),
                    &mut bitmap,
                ) != 0
                {
                    return None;
                }
            } else if GdipCreateBitmapFromFile(wide(path).as_ptr(), &mut bitmap) != 0 {
                return None;
            }
            Some(Self {
                bitmap,
                _bytes: bytes,
            })
        }
    }
}
fn valid(w: u32, h: u32) -> bool {
    w > 0 && h > 0 && w as u64 * h as u64 <= 48_000_000
}

pub fn sizing(w: u32, h: u32, width: i32, max: (i32, i32)) -> (i32, i32) {
    let ratio = h as f64 / w.max(1) as f64;
    let target = if width > 0 {
        width as f64
    } else {
        (w as f64).min(max.0 as f64).min(max.1 as f64 / ratio)
    };
    let x = target
        .min(8192.)
        .min(8192. / ratio)
        .min((16_777_216. / ratio).sqrt())
        .floor()
        .max(1.);
    let y = (x * ratio).round().clamp(1., 8192.);
    (x as i32, (y as i32).min(16_777_216 / x as i32))
}

// 先把原图缩放到最终尺寸，用完马上释放解码器及文件句柄。
pub fn photo(path: &str, width: i32, max: (i32, i32)) -> Option<Surface> {
    unsafe {
        let src = Original::open(path)?;
        let (mut w, mut h) = (0, 0);
        let img = src.bitmap.cast();
        GdipGetImageWidth(img, &mut w);
        GdipGetImageHeight(img, &mut h);
        if !valid(w, h) {
            return None;
        }
        let (dw, dh) = sizing(w, h, width, max);
        let mut s = Surface::new(dw, dh)?;
        let mut result = -1;
        s.paint(|canvas| {
            let g = canvas.g;
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
            let mut attr = null_mut();
            if GdipCreateImageAttributes(&mut attr) == 0 {
                GdipSetImageAttributesWrapMode(attr, WrapModeTileFlipXY, 0, 0);
            }
            result = GdipDrawImageRectRectI(
                g,
                img,
                0,
                0,
                dw,
                dh,
                0,
                0,
                w as i32,
                h as i32,
                UnitPixel,
                attr,
                0,
                null_mut(),
            );
            if !attr.is_null() {
                GdipDisposeImageAttributes(attr);
            }
        });
        if result != 0 {
            return None;
        }
        // 完全透明的窗口像素会穿透鼠标，保留极低透明度以支持拖动。
        for pixel in s.bytes().chunks_exact_mut(4) {
            pixel[3] = pixel[3].max(1);
        }
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn webp_and_release() {
        let _session = GraphicsSession::start().unwrap();
        for (format, bytes) in [
            (image_webp::ColorType::Rgb8, vec![224, 26, 34]),
            (image_webp::ColorType::Rgba8, vec![224, 26, 34, 175]),
        ] {
            let path = std::env::temp_dir().join(format!("贴图测试-{}.webp", std::process::id()));
            let mut data = vec![];
            image_webp::WebPEncoder::new(&mut data)
                .encode(&bytes.repeat(16), 4, 4, format)
                .unwrap();
            std::fs::write(&path, data).unwrap();
            let mut out = photo(path.to_str().unwrap(), 64, (400, 400)).unwrap();
            std::fs::remove_file(&path).unwrap();
            let center = &out.bytes()[(32 * 64 + 32) * 4..][..4];
            assert!(center[2] > center[0] * 3);
            assert_eq!(center[3], if bytes.len() == 4 { 175 } else { 255 });
        }
    }
    #[test]
    fn fit() {
        assert_eq!(sizing(4000, 3000, 0, (600, 400)), (533, 400));
        assert_eq!(sizing(200, 100, 700, (400, 400)), (700, 350));
        assert_eq!(sizing(100, 200, 0, (400, 400)), (100, 200));
        assert_eq!(sizing(8000, 8000, 8000, (400, 400)), (4096, 4096));
        assert!(!valid(9000, 9000));
    }
}
