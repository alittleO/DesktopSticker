// 生成多分辨率图标，使用与空白卡片相同的蓝天、山峦和落日。
fn shape(x: f64, y: f64, lo: f64, hi: f64, r: f64) -> bool {
    (x - x.clamp(lo + r, hi - r)).hypot(y - y.clamp(lo + r, hi - r)) <= r
}
fn pixel(x: f64, y: f64) -> Option<[u8; 3]> {
    if !shape(x, y, 0.025, 0.975, 0.22) {
        return None;
    }
    let color = if !shape(x, y, 0.087, 0.913, 0.165) {
        [255, 255, 255]
    } else if y > 0.79 - 0.26 * x + 0.038 * (x * 7.0).sin() {
        [11, 72, 94]
    } else if y > 0.49 + 0.36 * x - 0.11 * (x * 5.5).sin() {
        [17, 153, 156]
    } else if y > 0.34 + 0.73 * (x - 0.69).abs() {
        [49, 106, 201]
    } else if (x - 0.315).hypot(y - 0.295) < 0.122 {
        [255, 176, 54]
    } else {
        [177, 225, 255]
    };
    Some(color)
}

fn icon() -> Vec<u8> {
    let sizes = [16u32, 24, 32, 48, 64, 128];
    let mut bytes = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut images = Vec::new();
    for n in sizes {
        let mut data = Vec::new();
        for v in [40, n, n * 2, 0x00200001, 0, n * n * 4, 0, 0, 0, 0] {
            data.extend(v.to_le_bytes());
        }
        for y in (0..n).rev() {
            for x in 0..n {
                let mut c = [0u32; 4];
                for i in 0..4 {
                    for j in 0..4 {
                        if let Some(rgb) = pixel(
                            (x as f64 + (i as f64 + 0.5) / 4.) / n as f64,
                            (y as f64 + (j as f64 + 0.5) / 4.) / n as f64,
                        ) {
                            for k in 0..3 {
                                c[k] += rgb[2 - k] as u32;
                            }
                            c[3] += 1;
                        }
                    }
                }
                for k in 0..3 {
                    data.push((c[k] / c[3].max(1)) as u8);
                }
                data.push((c[3] * 255 / 16) as u8);
            }
        }
        data.resize(data.len() + (n.div_ceil(32) * 4 * n) as usize, 0);
        bytes.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        bytes.extend((data.len() as u32).to_le_bytes());
        bytes.extend(((6 + 16 * sizes.len() + images.len()) as u32).to_le_bytes());
        images.extend(data);
    }
    bytes.extend(images);
    bytes
}
