use compo_core::panda::*;
use std::io::Write;
fn main() {
    let poses: Vec<Pose> = vec![
        Pose::default(),
        Pose { mouth: 1.0, pitch: 0.28, ..Pose::default() },
        Pose { blink: 1.0, pitch: -0.62, roll: 0.12, ..Pose::default() },
        Pose { arm_l: -2.15, yaw: 0.4, look_x: 0.5, ..Pose::default() },
        Pose { arm_r: 2.1, bob: 0.1, ..Pose::default() },
    ];
    let (w, h) = (240usize, 264usize);
    let mut out = vec![255u8; w * poses.len() * h * 3];
    for (k, p) in poses.iter().enumerate() {
        let img = render(p, w, h);
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                let a = img.rgba[i + 3] as f32 / 255.0;
                let o = (y * w * poses.len() + k * w + x) * 3;
                for c in 0..3 {
                    out[o + c] = (img.rgba[i + c] as f32 * a + 240.0 * (1.0 - a)) as u8;
                }
            }
        }
    }
    let mut f = std::fs::File::create("/tmp/panda.ppm").unwrap();
    write!(f, "P6\n{} {}\n255\n", w * poses.len(), h).unwrap();
    f.write_all(&out).unwrap();
}
