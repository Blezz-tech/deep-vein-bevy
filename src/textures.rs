use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::render_asset::RenderAssetUsages;
use std::collections::HashMap;
use crate::model::{BKind, Ore};

pub struct Canvas {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}
impl Canvas {
    fn new(w: u32, h: u32) -> Self { Self { w, h, data: vec![0; (w * h * 4) as usize] } }
    fn px(&mut self, x: i32, y: i32, c: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { return; }
        let i = ((y as u32 * self.w + x as u32) * 4) as usize;
        self.data[i..i + 4].copy_from_slice(&c);
    }
    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: [u8; 4]) {
        for y in y0..y1 { for x in x0..x1 { self.px(x, y, c); } }
    }
    fn circle(&mut self, cx: i32, cy: i32, r: i32, c: [u8; 4]) {
        for y in -r..=r { for x in -r..=r { if x * x + y * y <= r * r { self.px(cx + x, cy + y, c); } } }
    }
    fn ellipse(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, c: [u8; 4]) {
        for y in -ry..=ry { for x in -rx..=rx {
            if (x * x) as f32 / (rx * rx) as f32 + (y * y) as f32 / (ry * ry) as f32 <= 1.0 { self.px(cx + x, cy + y, c); }
        } }
    }
    fn line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, c: [u8; 4]) {
        let dx = (x1 - x0).abs(); let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs(); let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.px(x0, y0, c);
            if x0 == x1 && y0 == y1 { break; }
            let e2 = 2 * err;
            if e2 >= dy { err += dy; x0 += sx; }
            if e2 <= dx { err += dx; y0 += sy; }
        }
    }
    fn thick_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, width: i32, c: [u8; 4]) {
        for o in -width / 2..=width / 2 { self.line(x0, y0 + o, x1, y1 + o, c); self.line(x0 + o, y0, x1 + o, y1, c); }
    }
    fn diamond(&mut self, cx: i32, cy: i32, r: i32, c: [u8; 4]) {
        for y in -r..=r { for x in -r..=r { if x.abs() + y.abs() <= r { self.px(cx + x, cy + y, c); } } }
    }
}

fn rgba(c: [u8; 3], a: u8) -> [u8; 4] { [c[0], c[1], c[2], a] }
fn shade(c: [u8; 3], d: i32) -> [u8; 4] { [c[0].saturating_add_signed(d as i8), c[1].saturating_add_signed(d as i8), c[2].saturating_add_signed(d as i8), 255] }
fn hash(x: u32, y: u32, s: u32) -> u32 { let mut v = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263)).wrapping_add(s.wrapping_mul(1442695041)); v = (v ^ (v >> 13)).wrapping_mul(1274126177); v ^ (v >> 16) }

fn image(images: &mut Assets<Image>, canvas: Canvas) -> Handle<Image> {
    let mut img = Image::new(
        Extent3d { width: canvas.w, height: canvas.h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        canvas.data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    img.sampler = bevy::render::texture::ImageSampler::nearest();
    images.add(img)
}

#[derive(Resource)]
pub struct GameTextures {
    pub tiles: Vec<Handle<Image>>,
    pub ores: Vec<Handle<Image>>,
    pub buildings: HashMap<BKind, Handle<Image>>,
    pub scout: Handle<Image>,
    pub mech: Handle<Image>,
    pub crawler: Handle<Image>,
    pub brute: Handle<Image>,
    pub drone: Handle<Image>,
    pub nest: Handle<Image>,
    pub enemy_core: Handle<Image>,
    pub glow: Handle<Image>,
    pub white: Handle<Image>,
}

pub fn build_textures(images: &mut Assets<Image>) -> GameTextures {
    let mut tiles = vec![];
    let bases = [[41,52,58], [57,58,68], [24,22,32], [18,25,30], [67,30,22]];
    for (kind, base) in bases.iter().enumerate() {
        for variant in 0..4u32 {
            let mut c = Canvas::new(48, 48);
            for y in 0..48u32 { for x in 0..48u32 {
                let n = (hash(x, y, variant + kind as u32 * 17) % 13) as i32 - 6;
                let mut col = shade(*base, n);
                if kind < 3 {
                    if y < 2 { col = shade(*base, 13 + n / 2); }
                    if y > 45 { col = shade(*base, -12 + n / 2); }
                    if x == 0 || x == 47 { col = shade(*base, -7 + n / 2); }
                } else if kind == 3 {
                    if x == 0 || y == 0 { col = [24, 32, 36, 255]; }
                    if x == 47 || y == 47 { col = [13, 19, 23, 255]; }
                }
                c.data[((y * 48 + x) * 4) as usize..((y * 48 + x) * 4 + 4) as usize].copy_from_slice(&col);
            }}
            if kind < 3 {
                let crack = shade(*base, -20);
                let ox = (variant as i32 * 9 + 8) % 26;
                c.line(ox, 6, ox + 8, 19, crack);
                c.line(ox + 8, 19, ox + 4, 31, crack);
                c.line(ox + 4, 31, ox + 13, 43, crack);
                if kind == 1 { c.line(34, 2, 22, 46, [72,70,76,70]); }
                if kind == 2 { c.line(6, 38, 42, 9, [75,58,95,60]); c.line(8, 40, 44, 11, [42,35,56,255]); }
            } else if kind == 3 {
                c.rect(8 + variant as i32 * 8, 12 + variant as i32 * 5, 11 + variant as i32 * 8, 14 + variant as i32 * 5, [42,50,52,180]);
                c.rect(30 - variant as i32 * 4, 35, 35 - variant as i32 * 4, 36, [7,12,15,200]);
                c.px(4, 4, [72,82,82,255]); c.px(43, 43, [6,10,13,255]);
            } else {
                for y in 0..48 { c.line(0, y, 47, (y + variant as i32 * 3) % 48, [111 + (y % 3 * 15) as u8, 45, 22, 255]); }
                c.line(0, 16 + variant as i32 * 4, 47, 12 + variant as i32 * 4, [244,139,45,255]);
                c.line(0, 17 + variant as i32 * 4, 47, 13 + variant as i32 * 4, [255,196,73,255]);
            }
            tiles.push(image(images, c));
        }
    }
    let ore_colors = [[0,0,0], [184,201,210], [228,147,104], [105,112,123], [105,219,229], [180,169,232]];
    let mut ores = vec![];
    for (oi, col) in ore_colors.iter().enumerate() {
        let mut c = Canvas::new(48, 48);
        if oi > 0 {
            for k in 0..7 {
                let angle = k as f32 * 2.4 + oi as f32;
                let r = 5.0 + (k % 3) as f32 * 4.0;
                let x = (24.0 + angle.cos() * r) as i32;
                let y = (24.0 + angle.sin() * r * 0.75) as i32;
                c.diamond(x, y, 6 - (k % 2), rgba([col[0]/3, col[1]/3, col[2]/3], 255));
                c.diamond(x, y - 1, 4 - (k % 2), rgba(*col, 255));
                c.px(x - 1, y - 2, [255,255,255,220]);
            }
        }
        ores.push(image(images, c));
    }
    let mut buildings = HashMap::new();
    for kind in [BKind::Core, BKind::Miner, BKind::Pole, BKind::Lamp, BKind::Smelter, BKind::Generator, BKind::Turret, BKind::Research, BKind::Electronics, BKind::Ammo, BKind::Geothermal, BKind::Storage, BKind::Wall] {
        buildings.insert(kind, image(images, building_canvas(kind)));
    }
    let glow = glow_texture(images);
    let mut white = Canvas::new(4,4); white.rect(0,0,4,4,[255,255,255,255]);
    GameTextures {
        tiles, ores, buildings,
        scout: unit_canvas(images, false),
        mech: unit_canvas(images, true),
        crawler: enemy_canvas(images, false),
        brute: enemy_canvas(images, true),
        drone: drone_canvas(images),
        nest: nest_canvas(images),
        enemy_core: enemy_core_canvas(images),
        glow,
        white: image(images, white),
    }
}

fn building_canvas(kind: BKind) -> Canvas {
    let mut c = Canvas::new(64, 64);
    c.ellipse(32, 43, 25, 13, [0,0,0,95]);
    match kind {
        BKind::Core => {
            c.circle(32,32,25,[16,24,28,255]); c.circle(32,32,22,[56,71,75,255]);
            for k in 0..8 { let a=k as f32*std::f32::consts::TAU/8.0; let x=(32.0+a.cos()*19.0) as i32; let y=(32.0+a.sin()*19.0) as i32; c.rect(x-3,y-3,x+4,y+4,[158,119,54,255]); }
            c.circle(32,32,13,[103,55,27,255]); c.circle(32,32,9,[244,166,42,255]); c.circle(30,30,4,[255,231,154,255]);
        }
        BKind::Miner => {
            c.thick_line(15,50,24,16,4,[86,101,105,255]); c.thick_line(49,50,40,16,4,[86,101,105,255]);
            c.rect(19,17,46,28,[44,56,61,255]); c.rect(22,19,43,25,[165,115,49,255]);
            c.thick_line(32,27,32,50,5,[147,155,155,255]); c.diamond(32,53,7,[203,209,205,255]);
            c.rect(11,49,54,56,[25,34,38,255]); c.rect(26,20,38,23,[255,191,80,255]);
        }
        BKind::Pole => {
            c.thick_line(32,56,32,8,4,[117,130,132,255]); c.thick_line(14,20,50,20,3,[117,130,132,255]); c.thick_line(19,32,45,32,3,[91,105,108,255]);
            c.circle(14,17,3,[185,121,57,255]); c.circle(50,17,3,[185,121,57,255]); c.rect(23,54,42,59,[45,54,56,255]);
        }
        BKind::Lamp => {
            c.thick_line(30,56,30,18,4,[109,122,125,255]); c.rect(22,52,40,58,[42,52,55,255]);
            c.rect(14,10,48,23,[36,48,53,255]); c.rect(18,22,44,27,[255,218,137,255]); c.rect(18,12,44,15,[81,92,92,255]);
        }
        BKind::Smelter | BKind::Generator | BKind::Ammo => {
            c.rect(10,22,54,55,[29,38,42,255]); c.rect(13,20,51,52,[66,76,79,255]);
            c.rect(16,8,25,25,[29,36,40,255]); c.rect(40,11,48,24,[29,36,40,255]);
            c.rect(16,37,48,48,[20,24,25,255]); c.rect(19,39,45,45,[238,111,39,255]);
            c.rect(24,26,40,31,[123,89,55,255]);
            if kind == BKind::Generator { c.circle(32,27,8,[167,169,160,255]); c.circle(32,27,4,[54,62,63,255]); }
            if kind == BKind::Ammo { c.rect(19,28,29,37,[181,137,67,255]); c.rect(35,28,45,37,[181,137,67,255]); }
        }
        BKind::Turret => {
            c.circle(32,36,18,[32,43,47,255]); c.circle(32,36,13,[96,107,106,255]);
            c.rect(28,24,58,33,[139,111,65,255]); c.rect(45,27,61,31,[38,47,49,255]); c.circle(30,36,6,[183,139,69,255]);
        }
        BKind::Research => {
            c.rect(11,18,53,54,[25,38,43,255]); c.rect(14,20,50,50,[55,79,84,255]);
            c.rect(17,24,47,40,[7,17,21,255]); c.rect(20,27,43,29,[101,213,218,200]); c.rect(20,33,37,35,[101,213,218,150]);
            c.line(32,18,32,7,[99,151,156,255]); c.circle(32,7,4,[105,213,223,255]);
        }
        BKind::Electronics => {
            c.rect(9,17,55,54,[20,39,41,255]); c.rect(12,20,52,51,[48,83,82,255]);
            for k in 0..4 { c.line(15, 27+k*6, 49, 27+k*6, [39,112,105,255]); }
            for k in 0..3 { c.circle(21+k*10,24,2,[116,214,174,255]); }
            c.rect(23,34,41,46,[14,28,29,255]); c.rect(26,37,38,43,[116,214,174,255]);
        }
        BKind::Geothermal => {
            c.circle(32,40,20,[43,46,48,255]); c.rect(12,40,52,55,[43,46,48,255]);
            for x in [20,32,44] { c.thick_line(x,40,x+if x==32{0}else if x<32{-4}else{4},12,5,[166,113,59,255]); }
            c.rect(22,46,42,52,[232,100,44,255]);
        }
        BKind::Storage => {
            c.rect(8,20,56,54,[45,47,43,255]); c.rect(11,23,53,51,[85,82,70,255]);
            for x in [20,32,44] { c.line(x,22,x,53,[36,39,36,255]); }
            c.rect(14,26,25,31,[203,149,69,255]); c.rect(15,27,24,30,[95,72,39,255]);
        }
        BKind::Wall => {
            c.rect(7,15,57,55,[37,44,46,255]); c.rect(10,18,54,52,[88,96,96,255]);
            c.rect(7,32,57,40,[194,148,58,255]);
            for y in [23,47] { for x in [15,28,41,52] { c.circle(x,y,2,[30,36,38,255]); } }
        }
    }
    c
}

fn unit_canvas(images: &mut Assets<Image>, mech: bool) -> Handle<Image> {
    let mut c = Canvas::new(48,48); c.ellipse(24,31,18,11,[0,0,0,100]);
    if mech {
        c.rect(7,13,39,37,[20,29,32,255]); c.rect(10,16,36,34,[75,100,103,255]); c.rect(17,10,33,40,[47,68,72,255]);
        c.rect(27,20,45,27,[135,174,171,255]); c.rect(37,22,47,25,[28,42,45,255]); c.circle(22,24,7,[26,39,43,255]);
    } else {
        c.rect(8,15,38,35,[19,29,33,255]); c.rect(11,18,35,32,[81,107,107,255]); c.rect(24,20,44,26,[135,190,187,255]);
        c.circle(19,24,6,[27,40,43,255]); c.circle(19,24,3,[119,211,207,255]);
    }
    c.rect(5,12,12,18,[12,18,21,255]); c.rect(5,31,12,37,[12,18,21,255]);
    image(images, c)
}
fn enemy_canvas(images: &mut Assets<Image>, brute: bool) -> Handle<Image> {
    let mut c = Canvas::new(48,48); let scale = if brute { 1.25 } else { 1.0 };
    let body = if brute { [91,48,44,255] } else { [76,43,42,255] };
    c.ellipse(24,25,(16.0*scale) as i32,(12.0*scale) as i32,[0,0,0,100]);
    for k in 0..3 { let x=13+k*8; c.thick_line(x,17,x-5,5,3,[126,67,56,255]); c.thick_line(x,32,x-5,44,3,[126,67,56,255]); }
    c.ellipse(25,25,(14.0*scale) as i32,(11.0*scale) as i32,body); c.circle(35,25,if brute {5}else{3},[255,100,65,255]);
    image(images,c)
}
fn drone_canvas(images: &mut Assets<Image>) -> Handle<Image> {
    let mut c=Canvas::new(32,32); c.rect(7,10,23,23,[190,142,59,255]); c.rect(10,12,20,20,[59,69,68,255]); c.rect(21,14,29,18,[38,47,48,255]); c.rect(9,12,13,15,[135,221,215,255]); image(images,c)
}
fn nest_canvas(images: &mut Assets<Image>) -> Handle<Image> {
    let mut c=Canvas::new(64,64); c.ellipse(32,35,27,17,[25,18,23,255]);
    for k in 0..6 { let a=k as f32*std::f32::consts::TAU/6.0; let x=(32.0+a.cos()*22.0) as i32; let y=(32.0+a.sin()*15.0) as i32; c.thick_line(32,32,x,y,4,[91,55,54,255]); }
    c.circle(32,32,7,[171,65,49,255]); image(images,c)
}
fn enemy_core_canvas(images: &mut Assets<Image>) -> Handle<Image> {
    let mut c=Canvas::new(96,96); c.circle(48,48,40,[28,20,26,255]);
    for k in 0..6 { let a=k as f32*std::f32::consts::TAU/6.0; let x=(48.0+a.cos()*30.0) as i32; let y=(48.0+a.sin()*30.0) as i32; c.thick_line(48,48,x,y,11,[111,48,47,255]); c.circle(x,y,9,[65,32,35,255]); }
    c.circle(48,48,20,[139,47,41,255]); c.circle(48,48,12,[239,91,60,255]); c.circle(44,44,5,[255,174,103,255]); image(images,c)
}
fn glow_texture(images: &mut Assets<Image>) -> Handle<Image> {
    let mut c=Canvas::new(128,128);
    for y in 0..128 { for x in 0..128 { let d=((x as f32-64.0).powi(2)+(y as f32-64.0).powi(2)).sqrt()/64.0; let a=((1.0-d).max(0.0).powi(2)*180.0) as u8; c.px(x,y,[255,255,255,a]); } }
    image(images,c)
}