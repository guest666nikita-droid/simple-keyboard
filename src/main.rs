use macroquad::prelude::*;
use macroquad::rand::{gen_range, srand};

const NX: i32 = 64;
const NY: i32 = 32;
const NZ: i32 = 64;
const GRAV: f32 = 28.0;

fn idx(x: i32, y: i32, z: i32) -> usize {
    ((y * NZ + z) * NX + x) as usize
}
fn inb(x: i32, y: i32, z: i32) -> bool {
    x >= 0 && y >= 0 && z >= 0 && x < NX && y < NY && z < NZ
}

fn mat_color(m: u8, x: i32, y: i32, z: i32) -> Color {
    let (r, g, b) = match m {
        1 => (0.70f32, 0.30f32, 0.25f32),
        2 => (0.62, 0.63, 0.66),
        3 => (0.75, 0.58, 0.36),
        _ => (0.4, 0.5, 0.7),
    };
    let n = (((x * 73) ^ (y * 151) ^ (z * 199)) as i32).rem_euclid(7);
    let k = 0.88 + n as f32 * 0.02 + (y as f32 / NY as f32) * 0.1;
    Color::new(r * k, g * k, b * k, 1.0)
}

struct Debris {
    pos: Vec3,
    vel: Vec3,
    mat: u8,
    rest: f32,
}

struct World {
    v: Vec<u8>,
    vis: Vec<(Vec3, Color)>,
    dirty: bool,
}

impl World {
    fn new() -> Self {
        let mut w = World { v: vec![0; (NX * NY * NZ) as usize], vis: Vec::new(), dirty: true };
        w.building(6, 6, 14, 12, 8, 1);
        w.building(30, 8, 12, 12, 6, 2);
        w.building(10, 36, 18, 14, 10, 3);
        w.building(46, 42, 5, 5, 22, 2); // башня
        // мост: два столба и балка
        for y in 0..8 {
            for dz in 0..2 {
                for dx in 0..2 {
                    w.set(30 + dx, y, 52 + dz, 2);
                    w.set(40 + dx, y, 52 + dz, 2);
                }
            }
        }
        for x in 30..42 {
            for z in 52..54 {
                w.set(x, 8, z, 3);
            }
        }
        // забор
        for x in 22..42 {
            for y in 0..3 {
                w.set(x, y, 28, 3);
            }
        }
        w
    }

    fn set(&mut self, x: i32, y: i32, z: i32, m: u8) {
        if inb(x, y, z) {
            self.v[idx(x, y, z)] = m;
        }
    }

    fn solid(&self, x: i32, y: i32, z: i32) -> bool {
        if y < 0 || x < 0 || z < 0 || x >= NX || z >= NZ {
            return true;
        }
        if y >= NY {
            return false;
        }
        self.v[idx(x, y, z)] != 0
    }

    fn solid_p(&self, p: Vec3) -> bool {
        self.solid(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32)
    }

    fn building(&mut self, x0: i32, z0: i32, w: i32, d: i32, h: i32, m: u8) {
        for x in x0..x0 + w {
            for z in z0..z0 + d {
                for y in 0..h {
                    let edge = x == x0 || x == x0 + w - 1 || z == z0 || z == z0 + d - 1;
                    if edge || y == h - 1 {
                        self.set(x, y, z, m);
                    }
                }
            }
        }
        let cx = x0 + w / 2;
        for y in 0..3 {
            self.set(cx, y, z0, 0);
            self.set(cx + 1, y, z0, 0);
        }
        if h >= 6 {
            let mut x = x0 + 2;
            while x < x0 + w - 3 {
                for y in 3..5 {
                    for &z in &[z0, z0 + d - 1] {
                        self.set(x, y, z, 0);
                        self.set(x + 1, y, z, 0);
                    }
                }
                x += 4;
            }
        }
    }

    // Список видимых (поверхностных) вокселей
    fn rebuild(&mut self) {
        self.vis.clear();
        for y in 0..NY {
            for z in 0..NZ {
                for x in 0..NX {
                    let m = self.v[idx(x, y, z)];
                    if m == 0 {
                        continue;
                    }
                    let open = !self.solid(x + 1, y, z)
                        || !self.solid(x - 1, y, z)
                        || !self.solid(x, y + 1, z)
                        || !self.solid(x, y - 1, z)
                        || !self.solid(x, y, z + 1)
                        || !self.solid(x, y, z - 1);
                    if open {
                        self.vis.push((
                            vec3(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5),
                            mat_color(m, x, y, z),
                        ));
                    }
                }
            }
        }
        self.dirty = false;
    }

    fn explode(&mut self, c: Vec3, r: f32, debris: &mut Vec<Debris>) {
        let ri = r.ceil() as i32;
        let (cx, cy, cz) = (c.x.floor() as i32, c.y.floor() as i32, c.z.floor() as i32);
        for x in cx - ri..=cx + ri {
            for y in cy - ri..=cy + ri {
                for z in cz - ri..=cz + ri {
                    if !inb(x, y, z) {
                        continue;
                    }
                    let p = vec3(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
                    let d = (p - c).length();
                    let m = self.v[idx(x, y, z)];
                    if d <= r && m != 0 {
                        self.v[idx(x, y, z)] = 0;
                        if debris.len() < 1500 && (x + y + z) % 2 == 0 {
                            let dir = (p - c).normalize_or_zero();
                            let sp = 4.0 + 10.0 * (1.0 - d / r);
                            debris.push(Debris {
                                pos: p,
                                vel: dir * sp + vec3(gen_range(-2.0, 2.0), gen_range(1.0, 5.0), gen_range(-2.0, 2.0)),
                                mat: m,
                                rest: 0.0,
                            });
                        }
                    }
                }
            }
        }
        self.collapse(debris);
        self.dirty = true;
    }

    // Всё, что не связано с землёй (y == 0), обрушивается
    fn collapse(&mut self, debris: &mut Vec<Debris>) {
        const DIRS: [(i32, i32, i32); 6] =
            [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)];
        let mut seen = vec![false; self.v.len()];
        let mut stack: Vec<(i32, i32, i32)> = Vec::new();
        for z in 0..NZ {
            for x in 0..NX {
                if self.v[idx(x, 0, z)] != 0 {
                    seen[idx(x, 0, z)] = true;
                    stack.push((x, 0, z));
                }
            }
        }
        while let Some((x, y, z)) = stack.pop() {
            for (dx, dy, dz) in DIRS.iter() {
                let (nx, ny, nz) = (x + dx, y + dy, z + dz);
                if inb(nx, ny, nz) {
                    let j = idx(nx, ny, nz);
                    if self.v[j] != 0 && !seen[j] {
                        seen[j] = true;
                        stack.push((nx, ny, nz));
                    }
                }
            }
        }
        for y in 0..NY {
            for z in 0..NZ {
                for x in 0..NX {
                    let i = idx(x, y, z);
                    if self.v[i] != 0 && !seen[i] {
                        debris.push(Debris {
                            pos: vec3(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5),
                            vel: vec3(gen_range(-0.5, 0.5), 0.0, gen_range(-0.5, 0.5)),
                            mat: self.v[i],
                            rest: 0.0,
                        });
                        self.v[i] = 0;
                    }
                }
            }
        }
    }
}

fn step_debris(world: &mut World, debris: &mut Vec<Debris>, dt: f32) {
    let mut i = 0;
    while i < debris.len() {
        let d = &mut debris[i];
        d.vel.y -= GRAV * dt;
        let old = d.pos;
        let mut p = old;
        let mut grounded = false;

        p.x += d.vel.x * dt;
        if world.solid_p(p) {
            p.x = old.x;
            d.vel.x *= -0.2;
        }
        p.y += d.vel.y * dt;
        if world.solid_p(p) {
            p.y = old.y;
            if d.vel.y < 0.0 {
                grounded = true;
            }
            d.vel.y *= -0.2;
            d.vel.x *= 0.6;
            d.vel.z *= 0.6;
        }
        p.z += d.vel.z * dt;
        if world.solid_p(p) {
            p.z = old.z;
            d.vel.z *= -0.2;
        }
        d.pos = p;

        if grounded && d.vel.length() < 2.0 {
            d.rest += dt;
        } else if !grounded {
            d.rest = 0.0;
        }
        let (settle, pos, mat) = (d.rest > 0.15, d.pos, d.mat);
        if settle {
            let (x, mut y, z) = (pos.x.floor() as i32, pos.y.floor() as i32, pos.z.floor() as i32);
            while y < NY && world.solid(x, y, z) {
                y += 1;
            }
            if y < NY {
                world.set(x, y, z, mat);
                world.dirty = true;
            }
            debris.swap_remove(i);
        } else {
            i += 1;
        }
    }
}

fn player_hits(world: &World, p: Vec3) -> bool {
    for &dx in &[-0.3f32, 0.3] {
        for &dz in &[-0.3f32, 0.3] {
            for &dy in &[0.05f32, 0.9, 1.7] {
                if world.solid_p(p + vec3(dx, dy, dz)) {
                    return true;
                }
            }
        }
    }
    false
}

fn window_conf() -> Conf {
    Conf { window_title: "Voxel Teardown".to_owned(), ..Default::default() }
}

#[macroquad::main(window_conf)]
async fn main() {
    srand(macroquad::miniquad::date::now() as u64);
    let mut world = World::new();
    let mut debris: Vec<Debris> = Vec::new();

    let mut pos = vec3(32.0, 0.0, 2.5);
    let mut vel = Vec3::ZERO;
    let mut yaw: f32 = std::f32::consts::FRAC_PI_2;
    let mut pitch: f32 = 0.0;

    let mut stick_id: Option<u64> = None;
    let mut stick_o = Vec2::ZERO;
    let mut stick_v = Vec2::ZERO;
    let mut look_id: Option<u64> = None;
    let mut look_last = Vec2::ZERO;
    let mut fire_id: Option<u64> = None;
    let mut jump_id: Option<u64> = None;
    let mut tool = 1usize;
    let mut cooldown = 0.0f32;
    let mut shake = 0.0f32;

    loop {
        let dt = get_frame_time().min(0.05);
        let w = screen_width();
        let h = screen_height();
        let u = h / 100.0;
        let fire_c = vec2(w - 18.0 * u, h - 24.0 * u);
        let fire_r = 11.0 * u;
        let jump_c = vec2(w - 38.0 * u, h - 12.0 * u);
        let jump_r = 8.0 * u;
        let tool_c = vec2(w - 10.0 * u, 10.0 * u);
        let tool_r = 6.0 * u;

        // ---------- Сенсорное управление ----------
        for t in touches() {
            match t.phase {
                TouchPhase::Started => {
                    if (t.position - fire_c).length() < fire_r {
                        fire_id = Some(t.id);
                    } else if (t.position - jump_c).length() < jump_r {
                        jump_id = Some(t.id);
                    } else if (t.position - tool_c).length() < tool_r {
                        tool = 1 - tool;
                    } else if t.position.x < w * 0.45 && stick_id.is_none() {
                        stick_id = Some(t.id);
                        stick_o = t.position;
                        stick_v = Vec2::ZERO;
                    } else if look_id.is_none() {
                        look_id = Some(t.id);
                        look_last = t.position;
                    }
                }
                TouchPhase::Moved | TouchPhase::Stationary => {
                    if Some(t.id) == stick_id {
                        stick_v = ((t.position - stick_o) / (10.0 * u)).clamp_length_max(1.0);
                    } else if Some(t.id) == look_id {
                        let d = t.position - look_last;
                        look_last = t.position;
                        yaw += d.x * 0.006;
                        pitch = (pitch - d.y * 0.006).clamp(-1.4, 1.4);
                    }
                }
                TouchPhase::Ended | TouchPhase::Cancelled => {
                    if Some(t.id) == stick_id {
                        stick_id = None;
                        stick_v = Vec2::ZERO;
                    }
                    if Some(t.id) == look_id {
                        look_id = None;
                    }
                    if Some(t.id) == fire_id {
                        fire_id = None;
                    }
                    if Some(t.id) == jump_id {
                        jump_id = None;
                    }
                }
            }
        }

        // ---------- Игрок: движение и гравитация ----------
        let fwd = vec3(yaw.cos(), 0.0, yaw.sin());
        let right = vec3(-yaw.sin(), 0.0, yaw.cos());
        let wish = fwd * (-stick_v.y) + right * stick_v.x;
        vel.x = wish.x * 6.0;
        vel.z = wish.z * 6.0;
        vel.y -= GRAV * dt;

        let grounded = player_hits(&world, pos - vec3(0.0, 0.12, 0.0));
        if jump_id.is_some() && grounded {
            vel.y = 9.0;
        }

        let mut np = pos;
        np.x += vel.x * dt;
        if player_hits(&world, np) {
            let mut up = np;
            up.y += 1.05;
            if grounded && !player_hits(&world, up) {
                np = up; // автоподъём на ступеньку из обломков
            } else {
                np.x = pos.x;
            }
        }
        let before_z = np.z;
        np.z += vel.z * dt;
        if player_hits(&world, np) {
            let mut up = np;
            up.y += 1.05;
            if grounded && !player_hits(&world, up) {
                np = up;
            } else {
                np.z = before_z;
            }
        }
        let before_y = np.y;
        np.y += vel.y * dt;
        if player_hits(&world, np) {
            np.y = before_y;
            vel.y = 0.0;
        }
        pos = np;
        if player_hits(&world, pos) {
            pos.y += 1.0; // выталкиваем, если засыпало обломками
        }

        let eye = pos + vec3(0.0, 1.6, 0.0);
        let look = vec3(pitch.cos() * yaw.cos(), pitch.sin(), pitch.cos() * yaw.sin());

        // ---------- Огонь ----------
        cooldown -= dt;
        if fire_id.is_some() && cooldown <= 0.0 {
            cooldown = 0.4;
            let mut t = 0.5;
            while t < 70.0 {
                let p = eye + look * t;
                if world.solid_p(p) {
                    let c = vec3(p.x, p.y.max(0.3), p.z);
                    let r = if tool == 0 { 2.5 } else { 5.0 };
                    world.explode(c, r, &mut debris);
                    shake = 1.0;
                    break;
                }
                t += 0.15;
            }
        }

        step_debris(&mut world, &mut debris, dt);
        if world.dirty {
            world.rebuild();
        }

        // ---------- Рендер ----------
        clear_background(Color::new(0.55, 0.75, 0.95, 1.0));
        shake = (shake - dt * 3.0).max(0.0);
        let off = vec3(gen_range(-1.0, 1.0), gen_range(-1.0, 1.0), gen_range(-1.0, 1.0)) * shake * 0.12;
        set_camera(&Camera3D {
            position: eye + off,
            target: eye + off + look,
            up: vec3(0.0, 1.0, 0.0),
            fovy: 1.15,
            ..Default::default()
        });

        draw_cube(vec3(NX as f32 / 2.0, -0.5, NZ as f32 / 2.0), vec3(NX as f32, 1.0, NZ as f32), None, Color::new(0.35, 0.5, 0.3, 1.0));
        for (p, c) in &world.vis {
            let rel = *p - eye;
            if rel.dot(look) < -1.5 || rel.length_squared() > 80.0 * 80.0 {
                continue;
            }
            draw_cube(*p, Vec3::ONE, None, *c);
        }
        for d in &debris {
            draw_cube(d.pos, vec3(0.9, 0.9, 0.9), None, mat_color(d.mat, d.pos.x as i32, d.pos.y as i32, d.pos.z as i32));
        }

        // ---------- HUD ----------
        set_default_camera();
        draw_rectangle(w / 2.0 - 1.5, h / 2.0 - 10.0, 3.0, 20.0, WHITE);
        draw_rectangle(w / 2.0 - 10.0, h / 2.0 - 1.5, 20.0, 3.0, WHITE);
        draw_circle(fire_c.x, fire_c.y, fire_r, Color::new(1.0, 0.2, 0.1, 0.45));
        draw_text("FIRE", fire_c.x - 4.0 * u, fire_c.y + 1.5 * u, 5.0 * u, WHITE);
        draw_circle(jump_c.x, jump_c.y, jump_r, Color::new(1.0, 1.0, 1.0, 0.3));
        draw_text("JUMP", jump_c.x - 3.5 * u, jump_c.y + 1.5 * u, 4.0 * u, WHITE);
        draw_circle(tool_c.x, tool_c.y, tool_r, Color::new(0.2, 0.6, 1.0, 0.45));
        draw_text("TOOL", tool_c.x - 3.5 * u, tool_c.y + 1.5 * u, 4.0 * u, WHITE);
        if stick_id.is_some() {
            draw_circle_lines(stick_o.x, stick_o.y, 10.0 * u, 3.0, WHITE);
            draw_circle(stick_o.x + stick_v.x * 10.0 * u, stick_o.y + stick_v.y * 10.0 * u, 4.0 * u, Color::new(1.0, 1.0, 1.0, 0.5));
        }
        let name = if tool == 0 { "Hammer" } else { "Bomb" };
        draw_text(&format!("{}  debris:{}  fps:{}", name, debris.len(), get_fps()), 10.0, 5.0 * u, 4.0 * u, WHITE);

        next_frame().await;
    }
          }
