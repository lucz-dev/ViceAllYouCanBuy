//! All four dealerships. v2/v3 inspections are leases, never inventory transactions.
//! Only the maker polls the task and owns its exact handle and camera.
use super::*;
#[path = "shopstands.rs"]
mod stands;
use crate::{shop::showroom::report, shoprooms as rooms};
use std::sync::{
    LazyLock,
    atomic::{AtomicU64, Ordering},
};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Dealer {
    Status,
    Marlin,
    Sunrise,
    Ubermacht,
}
impl Dealer {
    const ALL: [Self; 4] = [Self::Status, Self::Marlin, Self::Sunrise, Self::Ubermacht];
    fn desk(self) -> Point {
        crate::shop::showroom::DESKS[self as usize]
    }
    fn models(self) -> &'static [&'static str] {
        crate::shop::showroom::STOCK[self as usize]
    }
    fn in_showroom(self, pos: Point, room: u32) -> bool {
        let interior = match self {
            Self::Status => 389633,
            Self::Marlin => 317185,
            Self::Sunrise => 635393,
            Self::Ubermacht => {
                return (1..=i32::MAX as u32).contains(&room)
                    && crate::shop::showroom::nearby(self as usize, pos);
            }
        };
        let [x, y, z] = self.desk();
        room == interior && (pos[0] - x).hypot(pos[1] - y) <= 32. && (pos[2] - z).abs() <= 4.
    }
}
const DOORS: Addr = Addr(0x4a9_2fe0);
const SEAT: Addr = Addr(0x4a8_5110);
const HIGH_DETAIL: Addr = Addr(0x4a8_a1c0);
const REQUEST_DETAIL: Addr = Addr(0x4a8_d690);
const FORCE_HD: Addr = Addr(0x4a8_f790);
const LOD_MULTIPLIER: Addr = Addr(0x4a9_3cd0);
const LEASE: Duration = Duration::from_secs(4);
const BAYS: usize = 96;
type Point = [f32; 3];
type Entity = [u64; 2];

#[derive(Debug, Clone, Copy, PartialEq)]
struct Request {
    ahead: Option<&'static str>,
    dealer: Dealer,
    id: u64,
    name: &'static str,
    turn: i8,
    pitch: i8,
}
#[cfg(test)]
fn parse(s: &str) -> Option<Request> {
    let payload = s
        .trim()
        .strip_prefix("{\"order\":\"")?
        .strip_suffix("\"}")?;
    parse_payload(payload)
}
fn parse_payload(payload: &str) -> Option<Request> {
    let mut it = payload.split('|');
    let analog = match it.next()? {
        "v3" => true,
        "v2" => false,
        _ => return None,
    };
    let _last_purchase = it.next()?.parse::<u64>().ok()?;
    let id = it.next()?.parse::<u64>().ok()?;
    let key = it.next()?;
    if it.next()? != "o" {
        return None;
    }
    let axis = |field: &str| {
        let value = field.parse::<i8>().ok()?;
        match value {
            -100..=100 if analog => Some(value),
            -1..=1 => Some(value * 60),
            _ => None,
        }
    };
    let turn = axis(it.next()?)?;
    let pitch = if analog { axis(it.next()?)? } else { 0 };
    axis(it.next()?)?; // Reserved field for previous inspection protocols.
    let mut hints = it.next()?.splitn(2, ':');
    let beat = hints.next()?.parse::<u64>().ok()?;
    // Keep legacy Marlin leases valid. Never infer the branch from a model
    // shared by both shops, and never accept coordinates from the mailbox.
    let dealer = match it.next() {
        None => Dealer::Marlin,
        Some("sunrise") => Dealer::Sunrise,
        Some("status") => Dealer::Status,
        Some("uber") => Dealer::Ubermacht,
        _ => return None,
    };
    let name = *dealer.models().iter().find(|&&n| n == key)?;
    let ahead = hints.next().and_then(|hint| {
        dealer
            .models()
            .iter()
            .copied()
            .find(|&n| n == hint && n != name)
    });
    (id > 0 && beat > 0 && it.next().is_none()).then_some(Request {
        ahead,
        dealer,
        id,
        name,
        turn,
        pitch,
    })
}

#[derive(Default)]
struct Control {
    last: u64,
    request: Option<(Instant, Request)>,
    visit: Option<Visit>,
    layout: stands::Layout,
}
impl Control {
    fn current(&self) -> Option<Request> {
        self.request
            .filter(|(t, _)| t.elapsed() < LEASE)
            .map(|(t, mut r)| {
                // A lost release must not keep the camera moving for the entire lease.
                if t.elapsed() > Duration::from_millis(380) {
                    (r.turn, r.pitch) = (0, 0);
                }
                r
            })
    }
    fn receive(&mut self, at: Instant, data: &str) {
        self.request = parse_payload(data)
            .filter(|_| at.elapsed() < LEASE)
            .map(|r| (at, r));
    }
}
static STATE: LazyLock<Mutex<Control>> = LazyLock::new(Default::default);
static DUE: AtomicU64 = AtomicU64::new(u64::MAX);
pub(in crate::shoprooms) fn next_tick(now: u64) -> u64 {
    (now + 100).min(DUE.load(Ordering::Relaxed))
}

#[derive(Clone, Copy, Debug)]
struct Bay {
    dealer: Dealer,
    p: Point,
    yaw: f32,
}
impl Bay {
    // Radial search from the counter, starting on the customer's side.
    fn candidate(dealer: Dealer, k: usize, base: f32, z: f32) -> Self {
        let desk = dealer.desk();
        let d = [6.5, 9., 4.8, 11.5][(k / 2) % 4];
        let n = k / 8;
        let a = base
            + ((n + 1) / 2) as f32
                * if n % 2 == 0 { -1. } else { 1. }
                * std::f32::consts::FRAC_PI_6;
        Self {
            dealer,
            p: [desk[0] + a.cos() * d, desk[1] + a.sin() * d, z],
            yaw: a.to_degrees() - 90. * (k % 2) as f32,
        }
    }
    fn at(self, x: f32, y: f32, h: f32) -> Point {
        let (s, c) = self.yaw.to_radians().sin_cos();
        [
            self.p[0] + x * c - y * s,
            self.p[1] + x * s + y * c,
            self.p[2] + h,
        ]
    }
    fn overlaps(self, p: Point, w: f32, l: f32) -> bool {
        let (s, c) = self.yaw.to_radians().sin_cos();
        let (x, y) = (p[0] - self.p[0], p[1] - self.p[1]);
        (x * c + y * s).abs() < w && (y * c - x * s).abs() < l && (p[2] - self.p[2]).abs() < 2.5
    }
    fn centered(self, actual: Point) -> bool {
        // Grounding can change height, but should never shift the display sideways.
        (actual[0] - self.p[0]).hypot(actual[1] - self.p[1]) <= 0.10
            && rooms::dist(actual, self.p) <= 1.65
    }
    fn spawn(self) -> [f32; 4] {
        [self.p[0], self.p[1], self.p[2], self.yaw]
    }
}

// SAFETY: all probes are made on the active script thread.
unsafe fn floor(image: usize, p: Point, dealer: Dealer) -> Option<f32> {
    let height = dealer.desk()[2];
    unsafe {
        rooms::ray(
            image,
            [p[0], p[1], height + 1.25],
            [p[0], p[1], height - 2.1],
            if dealer == Dealer::Status { 1 | 16 } else { 1 },
        )
    }
    .map(|(_, hit)| hit[2])
    .filter(|z| z.is_finite())
}
unsafe fn inside(image: usize, p: Point, room: u32) -> bool {
    unsafe { call(image + INTERIOR_AT, &place(p))[0] as u32 == room }
}

fn retry_stand(reason: usize, elapsed: u64) -> bool {
    matches!(reason, 5..=7) && elapsed < 180
}

unsafe fn check_bay(
    image: usize,
    b: Bay,
    room: u32,
    pos: Point,
    w: f32,
    l: f32,
) -> Result<(), usize> {
    // SAFETY: maker thread. Test the footprint and a margin for walking.
    unsafe {
        if b.overlaps(pos, w + 0.6, l + 0.6) || b.overlaps(b.dealer.desk(), w + 0.6, l + 0.6) {
            return Err(0);
        }
        if !inside(image, b.at(0., 0., 1.), room) {
            return Err(1);
        }
        if floor(image, b.p, b.dealer).is_none_or(|z| (z - b.p[2]).abs() > 0.18) {
            return Err(2);
        }
        if rooms::ray(
            image,
            [pos[0], pos[1], b.p[2] + 1.35],
            b.at(0., 0., 1.35),
            1,
        )
        .is_some()
        {
            return Err(3);
        }
        for x in [-w, w] {
            for y in [-l, l] {
                let p = b.at(x, y, 1.);
                if !inside(image, p, room)
                    || floor(image, p, b.dealer).is_none_or(|z| (z - b.p[2]).abs() > 0.18)
                {
                    return Err(4);
                }
            }
        }
        for h in [0.42, 1.22] {
            for x in [-w, 0., w] {
                if rooms::ray(image, b.at(x, -l, h), b.at(x, l, h), 0xffff_ffff).is_some() {
                    return Err(5);
                }
            }
            for y in [-l, 0., l] {
                if rooms::ray(image, b.at(-w, y, h), b.at(w, y, h), 0xffff_ffff).is_some() {
                    return Err(5);
                }
            }
        }
        if rooms::vehicles_near(image, b.p, 5.2)
            .iter()
            .any(|(_, p, _)| b.overlaps(*p, w + 2.6, l + 2.6))
        {
            return Err(6);
        }
        if rooms::people_within(image, b.p, 9.)
            .iter()
            .any(|(_, _, p)| b.overlaps(*p, w + 0.45, l + 0.45))
        {
            return Err(7);
        }
        Ok(())
    }
}

fn motorcycle(name: &str) -> bool {
    crate::shop::showroom::MOTORCYCLES.contains(&name)
}

// Fixed framing with a closer preset for bikes.
fn framing(name: &str, radius: f32) -> (f32, f32) {
    if motorcycle(name) {
        (radius * 0.62, 0.65)
    } else {
        (radius, 0.82)
    }
}

// Exact integral of a first-order velocity response. Use a short brake on
// release and reversals so small stick corrections settle close to the target.
fn motion(velocity: &mut f32, target: f32, dt: f32) -> f32 {
    let tau = if target == 0. || target * *velocity < 0. {
        0.032
    } else {
        0.075
    };
    let old = *velocity;
    let delta = (target - old) * (1. - (-dt / tau).exp());
    *velocity += delta;
    if target == 0. && velocity.abs() < 0.0005 {
        *velocity = 0.;
    }
    target * dt - tau * delta
}

#[derive(Default)]
struct Camera {
    handle: i32,
    angle: f32,
    pitch: f32,
    radius: f32,
    velocity: [f32; 2],
    visible_radius: Option<f32>,
    last: u64,
    failed: bool,
}
impl Camera {
    fn adjust(&mut self, turn: i8, pitch: i8, now: u64) -> f32 {
        let elapsed = now.saturating_sub(self.last);
        self.last = now;
        if elapsed > 200 {
            self.velocity = [0.; 2];
            return 0.;
        }
        let dt = elapsed.min(80) as f32 * 0.001;
        let x = turn as f32 * 0.01;
        let y = pitch as f32 * 0.01;
        let norm = x.hypot(y).max(1.);
        self.angle = (self.angle + motion(&mut self.velocity[0], x / norm * 2.45, dt))
            .rem_euclid(std::f32::consts::TAU);
        let elevation = self.pitch + motion(&mut self.velocity[1], y / norm * 1.2, dt);
        self.pitch = elevation.clamp(-3f32.to_radians(), 55f32.to_radians());
        if self.pitch != elevation {
            self.velocity[1] = 0.;
        }
        dt
    }
    fn eye(&self, at: Point, distance: f32) -> Point {
        let (s, c) = self.pitch.sin_cos();
        let (y, x) = self.angle.sin_cos();
        [
            at[0] + distance * c * x,
            at[1] + distance * c * y,
            at[2] + distance * s,
        ]
    }
    fn clearance(&mut self, radius: f32, hit: Option<f32>, dt: f32) -> f32 {
        let limit = hit.map_or(radius, |d| (d - 0.25).clamp(0.6, radius));
        // Move inside an obstruction immediately. Ease back out as it clears.
        let d = match self.visible_radius {
            Some(old) if limit > old => old + (limit - old) * (1. - (-dt / 0.09).exp()),
            _ => limit,
        };
        // Once clear, restore the standard distance.
        self.visible_radius = (radius - d > 0.001).then_some(d);
        d
    }
    unsafe fn close(&mut self, image: usize) {
        if self.handle == 0 {
            return;
        }
        let c = std::mem::take(&mut self.handle) as u64;
        // SAFETY: only the camera created on this maker thread.
        unsafe {
            call(image + rooms::RENDER_SCRIPT_CAMS, &[0, 0, 0, 1, 0, 0]);
            call(image + rooms::SET_CAM_ACTIVE, &[c, 0]);
            call(image + rooms::DESTROY_CAM, &[c, 0]);
        }
        tracing::info!("showroom display: gameplay camera restored");
    }
    unsafe fn draw(&mut self, image: usize, b: Bay, r: Request, now: u64) {
        // SAFETY: same owner and camera ABI as rooms::cam_point.
        unsafe {
            if self.failed {
                return;
            }
            let start = self.handle == 0;
            if start {
                let mut owner = 0u32;
                let addr = image + rooms::SCRIPT_OWNER;
                if addr != 0 {
                    let owner_id: extern "C" fn(*mut u32) = std::mem::transmute(addr);
                    owner_id(&mut owner);
                }
                let id = if owner != 0
                    && [
                        rooms::CREATE_CAMERA,
                        rooms::SET_CAM_COORD,
                        rooms::POINT_CAM_AT_COORD,
                        rooms::SET_CAM_ACTIVE,
                        rooms::SET_CAM_FOV,
                        rooms::RENDER_SCRIPT_CAMS,
                        rooms::DESTROY_CAM,
                    ]
                    .iter()
                    .all(|&a| image + a != 0)
                {
                    call(image + rooms::CREATE_CAMERA, &[rooms::SCRIPTED_CAMERA, 1])[0] as i32
                } else {
                    0
                };
                if id == 0 || id == -1 {
                    self.failed = true;
                    report("Camera unavailable. Return to the dealership menu.".into());
                    return;
                }
                self.handle = id;
                self.last = now;
                tracing::info!("showroom display: manual camera {id}");
            }
            let dt = self.adjust(r.turn, r.pitch, now);
            let (radius, height) = framing(r.name, self.radius);
            let at = b.at(0., 0., height);
            let hit = rooms::ray(image, at, self.eye(at, radius), 1 | 16);
            let d = self.clearance(radius, hit.map(|h| h.0), dt);
            let (q, t) = (place(self.eye(at, d)), place(at));
            let c = self.handle as u64;
            call(image + rooms::SET_CAM_COORD, &[c, q[0], q[1], 0]);
            call(image + rooms::POINT_CAM_AT_COORD, &[c, t[0], t[1]]);
            let tight = if motorcycle(r.name) { 2.15 } else { 3.7 };
            call(
                image + rooms::SET_CAM_FOV,
                &[c, f(52. + (tight - d).max(0.) * 10.)],
            );
            if start {
                call(image + rooms::SET_CAM_ACTIVE, &[c, 1]);
                call(image + rooms::RENDER_SCRIPT_CAMS, &[1, 0, 0, 1, 0, 0]);
            }
        }
    }
}

// A model being resident does not imply the finished vehicle is detailed.
// Check again after trim installation. The timeout keeps the camera usable
// on vehicles that do not report high detail before they enter the view.
struct Detail {
    placed: u64,
    stable_since: Option<u64>,
    next_request: u64,
    visible: bool,
    confirmed: bool,
}
impl Detail {
    // On some models HD only arrives after the camera can see the vehicle.
    // Keep requesting it in view, independently of the bay clearance timeout.
    const PREVIEW_DELAY_MS: u64 = 240;
    fn new(now: u64) -> Self {
        Self {
            placed: now,
            stable_since: None,
            next_request: now,
            visible: false,
            confirmed: false,
        }
    }
    fn observe(&mut self, now: u64, high: bool) {
        if high {
            let since = *self.stable_since.get_or_insert(now);
            self.confirmed =
                now.saturating_sub(since) >= 100 && now.saturating_sub(self.placed) >= 200;
        } else {
            self.stable_since = None;
        }
        self.visible |= self.confirmed || now.saturating_sub(self.placed) >= Self::PREVIEW_DELAY_MS;
    }
    unsafe fn ready(&mut self, image: usize, h: Entity, now: u64, name: &str) -> bool {
        if self.confirmed || (self.visible && now.saturating_sub(self.placed) > 8000) {
            return true;
        }
        let fresh = now == self.placed && self.next_request == now;
        let was_visible = self.visible;
        // SAFETY: the maker validated the actual display handle and model this tick.
        // All four calls are optional. No global scene, camera or player LOD changes.
        unsafe {
            if fresh {
                if image + FORCE_HD != 0 {
                    call(image + FORCE_HD, &[h[0], h[1], 1]);
                }
                if image + LOD_MULTIPLIER != 0 {
                    call(image + LOD_MULTIPLIER, &[h[0], h[1], f(2.0)]);
                }
            }
            if now >= self.next_request && self.stable_since.is_none() {
                if image + REQUEST_DETAIL != 0 {
                    call(image + REQUEST_DETAIL, &h);
                }
                self.next_request = now + if self.visible { 500 } else { 200 };
            }
            let high = image + HIGH_DETAIL != 0 && call(image + HIGH_DETAIL, &h)[0] & 255 != 0;
            self.observe(now, high);
        }
        if self.confirmed {
            tracing::info!(
                "showroom display: {name} HD confirmed in {} ms, after camera={was_visible}",
                now - self.placed
            );
        } else if self.visible && !was_visible {
            tracing::info!(
                "showroom display: {name} HD not confirmed after {} ms, opening camera and retrying",
                now - self.placed
            );
        }
        self.visible
    }
}

struct Task {
    ptr: usize,
    holder: [u64; 4],
    since: u64,
}
#[derive(Clone, Copy)]
struct NextModel {
    id: u64,
    model: u64,
    since: u64,
}
struct Visit {
    warm: Option<u64>,
    next: Option<NextModel>,
    retiring: bool,
    announced: bool,
    id: u64,
    name: &'static str,
    model: u64,
    save: u64,
    room: u32,
    owner: u32,
    start: u64,
    base: f32,
    z: f32,
    index: usize,
    rejected: [u8; 8],
    bay: Bay,
    fixed: bool,
    blocked_since: Option<u64>,
    aligned: std::vec::IntoIter<Bay>,
    platform_scan: usize,
    platforms: Vec<Bay>,
    camera: Camera,
    loading: bool,
    detail: Option<Detail>,
    pending: Option<Task>,
    car: Entity,
    closing: bool,
    retry: u64,
}
impl Visit {
    unsafe fn begin(
        image: usize,
        pos: Point,
        r: Request,
        room: u32,
        owner: u32,
        now: u64,
        layout: &mut stands::Layout,
    ) -> Result<Self, &'static str> {
        let desk = r.dealer.desk();
        if !r.dealer.in_showroom(pos, room)
            || !crate::modsave::ready()
            || !rooms::spawn_allowed(image)
        {
            return Err("View unavailable. Return to the dealership desk and try again.");
        }
        if [
            REQUEST_MODEL,
            HAS_MODEL_LOADED,
            MODEL_RELEASE,
            CREATE_VEHICLE,
            TASK_PIN,
            TASK_UNPIN,
            DELETE_VEHICLE,
            DOES_EXIST,
            rooms::GET_ENTITY_MODEL,
            INTERIOR_AT,
            INTERIOR_OF,
            DOORS,
            SEAT,
            MISSION_ENTITY,
            SET_COORDS_NO_OFFSET,
            SET_ROTATION,
            ON_GROUND,
            FREEZE,
            ENGINE_ON,
            rooms::LOS_PROBE,
            rooms::SHAPE_RESULT,
            rooms::ENTITY_HANDLE,
            PRESETS,
            APPLY_PRESET,
            DIRT_SET,
            GET_COORDS,
            rooms::MODEL_DIMENSIONS,
        ]
        .iter()
        .any(|&a| image + a == 0)
        {
            return Err("Display unavailable on this game build.");
        }
        let model = mm3(r.name);
        // SAFETY: maker active, player at the requested desk, model from its allowlist.
        let z = unsafe { floor(image, pos, r.dealer) }
            .ok_or("Could not verify the showroom floor. Go back and try again.")?;
        let base = (pos[1] - desk[1]).atan2(pos[0] - desk[0]);
        tracing::info!(
            "showroom display: {:?} {} session {}, room {room}, player {pos:?}, floor {z}",
            r.dealer,
            r.name,
            r.id
        );
        let save = crate::modsave::generation();
        let stand = layout.visit(save, r.dealer, room);
        let bay = stand.map_or_else(|| Bay::candidate(r.dealer, 0, base, z), |s| s.bay);
        let mut aligned = Vec::new();
        if stand.is_none() {
            // Known free positions from previous visits. Validate before first use.
            match r.dealer {
                Dealer::Status => {
                    aligned.push(Bay {
                        dealer: r.dealer,
                        p: [-579.6226, 1474.9543, 2.0480578],
                        yaw: 0.040296763,
                    });
                    aligned.extend(unsafe { layout.scan(image, room, pos) });
                }
                Dealer::Marlin => aligned.push(Bay {
                    dealer: r.dealer,
                    p: [-1638.5704, -1721.748, 4.363386],
                    yaw: 27.510569,
                }),
                Dealer::Sunrise | Dealer::Ubermacht => {}
            }
        }
        unsafe { call(image + REQUEST_MODEL, &[model]) };
        Ok(Self {
            id: r.id,
            name: r.name,
            warm: None,
            next: None,
            retiring: false,
            announced: false,
            model,
            save,
            room,
            owner,
            start: now,
            base,
            z,
            index: 0,
            rejected: [0; 8],
            bay,
            fixed: stand.is_some(),
            blocked_since: None,
            aligned: aligned.into_iter(),
            platform_scan: 0,
            platforms: Vec::new(),
            camera: Camera {
                handle: 0,
                angle: stand.map_or(bay.yaw.to_radians() + 0.85, |s| s.angle),
                pitch: stand.map_or(11.5f32.to_radians(), |s| s.pitch),
                radius: stand.map_or(5.4, |s| s.radius),
                last: now,
                ..Camera::default()
            },
            loading: true,
            detail: None,
            pending: None,
            car: [0; 2],
            closing: false,
            retry: 0,
        })
    }
    unsafe fn exists(&self, image: usize) -> bool {
        unsafe {
            self.car != [0; 2]
                && call(image + DOES_EXIST, &self.car)[0] & 255 != 0
                && call(image + rooms::GET_ENTITY_MODEL, &self.car)[0] == self.model
        }
    }
    unsafe fn release(&mut self, image: usize) {
        if std::mem::take(&mut self.loading) {
            unsafe { call(image + MODEL_RELEASE, &[self.model]) };
        }
    }
    unsafe fn cleanup(&mut self, image: usize, now: u64) -> bool {
        // SAFETY: only the returned entity. Never find a substitute by proximity.
        unsafe {
            if self.closing {
                self.cancel_next(image);
                self.prefetch(image, None);
                self.camera.close(image);
            }
            if self.pending.is_some() {
                return false;
            }
            self.release(image);
            if now < self.retry {
                return false;
            }
            if !self.exists(image) {
                return true;
            }
            let h = self.car;
            if tie_of(image, h).0 & 0xf000_0000 == 0xc000_0000 {
                tracing::warn!(
                    "showroom display: inventory tie detected, leaving vehicle untouched"
                );
                return true;
            }
            if self.detail.take().is_some() {
                if image + FORCE_HD != 0 {
                    call(image + FORCE_HD, &[h[0], h[1], 0]);
                }
                if image + LOD_MULTIPLIER != 0 {
                    call(image + LOD_MULTIPLIER, &[h[0], h[1], f(1.0)]);
                }
            }
            self.retry = now + 100;
            let seats: &[u32] = if motorcycle(self.name) {
                &[u32::MAX, 0]
            } else {
                &[u32::MAX, 0, 1, 2]
            };
            for &seat in seats {
                let ped = call(image + SEAT, &[h[0], h[1], u64::from(seat)]);
                if ped[0] != 0 || ped[1] != 0 {
                    return false;
                }
            }
            #[repr(align(16))]
            struct Aligned(Entity);
            let mut handle = Aligned(h);
            call(image + MISSION_ENTITY, &[h[0], h[1], 1, 1]);
            call(image + DELETE_VEHICLE, &[handle.0.as_mut_ptr() as u64]);
            // A cleared handle signals success. Never query a deleted handle.
            if handle.0 == [0; 2] {
                self.car = [0; 2];
                true
            } else {
                false
            }
        }
    }
    // A replacement holds only a model request. The old car stays visible until
    // the new model is resident. No second creation or second camera is needed.
    unsafe fn prefetch(&mut self, image: usize, name: Option<&str>) {
        let model = name.map(mm3);
        if self.warm == model {
            return;
        }
        unsafe {
            if let Some(old) = self.warm.take() {
                call(image + MODEL_RELEASE, &[old]);
            }
            if let Some(new) = model {
                call(image + REQUEST_MODEL, &[new]);
                self.warm = Some(new);
            }
        }
    }
    unsafe fn cancel_next(&mut self, image: usize) {
        if let Some(next) = self.next.take() {
            unsafe { call(image + MODEL_RELEASE, &[next.model]) };
        }
    }

    unsafe fn replace(&mut self, image: usize, r: Request, now: u64) -> Result<bool, &'static str> {
        unsafe {
            if self.next.is_some_and(|n| n.id != r.id) {
                self.cancel_next(image);
            }
            if self.name == r.name && !self.retiring {
                self.id = r.id;
                self.announced = false;
                return Ok(true);
            }
            if self.next.is_none() {
                let model = mm3(r.name);
                if self.warm == Some(model) {
                    self.warm = None;
                    tracing::info!("showroom display: prefetch hit {}", r.name);
                } else {
                    self.prefetch(image, None);
                    call(image + REQUEST_MODEL, &[model]);
                }
                self.next = Some(NextModel {
                    id: r.id,
                    model,
                    since: now,
                });
                tracing::info!(
                    "showroom display: switch {} -> {} session {}, streaming started",
                    self.name,
                    r.name,
                    r.id
                );
            }
            let next = self.next.unwrap();
            if now.saturating_sub(next.since) > 15_000 {
                return Err("Vehicle switch timed out. Please try again.");
            }
            if self.pending.is_some() || call(image + HAS_MODEL_LOADED, &[next.model])[0] & 255 == 0
            {
                return Ok(false);
            }
            if !self.retiring {
                self.fixed |= self.detail.is_some();
                self.retiring = true;
                self.retry = 0;
            }
            if !self.cleanup(image, now) {
                return Ok(false);
            }
            self.next = None; // transfer the held request to this visit
            self.name = r.name;
            self.model = next.model;
            self.id = next.id;
            self.start = next.since;
            self.loading = true;
            self.retiring = false;
            self.retry = 0;
            self.blocked_since = None;
            self.car = [0; 2];
            self.detail = None;
            self.announced = false;
            self.camera.velocity = [0.; 2];
            self.camera.last = now;
            tracing::info!(
                "showroom display: {} resident and bay released after {} ms",
                r.name,
                now.saturating_sub(next.since)
            );
            Ok(true)
        }
    }

    unsafe fn advance(
        &mut self,
        image: usize,
        native: usize,
        pos: Point,
        now: u64,
    ) -> Result<(), &'static str> {
        // SAFETY: maker thread, bounded search. Only one outstanding creation.
        unsafe {
            if self.car != [0; 2] {
                if !self.exists(image) {
                    return Err("Display vehicle gone. Return to the desk.");
                }
                return Ok(());
            }
            if now > self.start + 15_000 {
                return Err("Vehicle loading timed out. Go back and try again.");
            }
            // Probe each radial point once during loading. Test raised surfaces
            // before the plain floor, with a bounded number of rays per frame.
            if self.bay.dealer == Dealer::Status && !self.fixed && self.platform_scan < BAYS {
                for _ in 0..6 {
                    let k = self.platform_scan;
                    self.platform_scan += 2;
                    let mut b = Bay::candidate(Dealer::Status, k, self.base, self.z);
                    if let Some(z) = floor(image, b.p, Dealer::Status)
                        && (0.10..=0.90).contains(&(z - self.z))
                    {
                        b.p[2] = z;
                        self.platforms.push(b);
                        self.platforms.push(Bay {
                            yaw: b.yaw - 90.,
                            ..b
                        });
                    }
                }
                if self.platform_scan < BAYS {
                    return Ok(());
                }
                tracing::info!(
                    "showroom display: Status raised surface candidates {}",
                    self.platforms.len() / 2
                );
            }
            if call(image + HAS_MODEL_LOADED, &[self.model])[0] & 255 == 0 {
                return Ok(());
            }
            let (half_width, half_length) = if motorcycle(self.name) {
                (0.55, 1.30)
            } else {
                (0.9, 2.)
            };
            let (w, l) = dims(image, self.model).map_or((1.5, 3.0), |(lo, hi)| {
                (
                    lo[0].abs().max(hi[0].abs()).max(half_width) + 0.5,
                    lo[1].abs().max(hi[1].abs()).max(half_length) + 0.5,
                )
            });
            // Reserve enough space for a car even if the first preview is a bike.
            let (w, l) = if self.fixed {
                (w, l)
            } else {
                (w.max(1.65), l.max(3.25))
            };
            // Bound the search per callback, including on slow frames.
            let mut attempts = 0;
            let b = loop {
                attempts += 1;
                let mut b = if self.fixed {
                    if now < self.retry {
                        return Ok(());
                    }
                    self.bay
                } else if let Some(bay) = self.aligned.next().or_else(|| self.platforms.pop()) {
                    bay
                } else {
                    let mut b = Bay::candidate(self.bay.dealer, self.index, self.base, self.z);
                    // The Ubermacht map pin is outside. Search around the visitor inside.
                    if b.dealer == Dealer::Ubermacht {
                        let desk = b.dealer.desk();
                        b.p[0] += pos[0] - desk[0];
                        b.p[1] += pos[1] - desk[1];
                    }
                    self.index += 1;
                    b
                };
                // The showroom may have raised platforms. Measure the actual surface
                // at each candidate, then verify all four corners at that elevation.
                if !self.fixed && b.dealer == Dealer::Status {
                    b.p[2] = floor(image, b.p, b.dealer)
                        .filter(|z| (z - self.z).abs() <= 0.9)
                        .unwrap_or(self.z);
                }
                if let Err(reason) = check_bay(image, b, self.room, pos, w, l) {
                    if self.fixed {
                        let since = *self.blocked_since.get_or_insert(now);
                        // Allow residual collisions a few frames. A wall needs a new sightline.
                        if retry_stand(reason, now.saturating_sub(since)) {
                            self.retry = now + 32;
                            return Ok(());
                        }
                        tracing::warn!(
                            "showroom display: fixed bay blocked, reason={reason}, {b:?}, searching nearby"
                        );
                        self.fixed = false;
                        self.index = 0;
                        self.retry = 0;
                        self.rejected = [0; 8];
                        self.base =
                            (pos[1] - b.dealer.desk()[1]).atan2(pos[0] - b.dealer.desk()[0]);
                        return Ok(());
                    }
                    self.rejected[reason] += 1;
                    if self.index >= BAYS {
                        tracing::warn!(
                            "showroom display: rejected (desk, interior, floor, sightline, corners, obstacle, vehicle, pedestrian) = {:?}",
                            self.rejected
                        );
                        tracing::warn!(
                            "showroom display: no indoor bay of {:.1} x {:.1} in {} after {BAYS} checks",
                            w * 2.,
                            l * 2.,
                            self.room
                        );
                        return Err("No clear space inside the showroom. Go back and try again.");
                    }
                    if attempts < 3 {
                        continue;
                    }
                    return Ok(());
                }
                break b;
            };
            if !rooms::spawn_allowed(image) {
                return Err("Display unavailable. Please try again later.");
            }
            let (ptr, holder) = start_vehicle(image, native, self.model, b.spawn())
                .ok_or("Could not create display vehicle. Go back and retry.")?;
            tracing::info!(
                "showroom display: bay {} {:?} for {}",
                self.index,
                b,
                self.name
            );
            self.bay = b;
            if !self.fixed {
                self.camera.angle = b.yaw.to_radians() + 0.85;
            }
            self.pending = Some(Task {
                ptr,
                holder,
                since: now,
            });
            Ok(())
        }
    }
    unsafe fn place_car(&mut self, image: usize) -> Result<(), &'static str> {
        let h = self.car;
        // SAFETY: just completed the creation of our specific stock model.
        unsafe {
            if !self.exists(image) {
                return Err("Could not load vehicle. Go back and try again.");
            }
            let trim = crate::shop::spec_item_of(self.name).and_then(stock::preset);
            let mut slot = 0u64;
            call(image + PRESETS, &[h[0], h[1], &mut slot as *mut u64 as u64]);
            let trim = trim.filter(|t| array_u32(slot).contains(t));
            if let Some(t) = trim {
                call(image + APPLY_PRESET, &[h[0], h[1], u64::from(t)]);
            }
            let (p, grounded) = settle(image, h, self.bay.spawn());
            call(image + DOORS, &[h[0], h[1], 2]);
            call(image + DIRT_SET, &[h[0], h[1], f(0.)]);
            // Hold the original model request through inspection, until cleanup.
            let room = call(image + INTERIOR_OF, &h)[0] as u32;
            tracing::info!(
                "showroom display: {} at {p:?}, room={room}, grounded={grounded}, preset={trim:x?}",
                self.name
            );
            if !p.iter().all(|v| v.is_finite())
                || !self.bay.centered(p)
                || (room != 0 && room != self.room)
                || !inside(image, [p[0], p[1], self.bay.p[2] + 1.], self.room)
                || !grounded
            {
                return Err("Unable to position vehicle indoors. Go back and retry.");
            }
            crate::shop_events::reply(format!("spawned|{}|{}", self.id, self.name));
            Ok(())
        }
    }
    unsafe fn run(
        &mut self,
        image: usize,
        m: rooms::Maker,
        pos: Point,
        room: u32,
        req: Option<Request>,
        now: u64,
    ) -> bool {
        if m.thread != self.owner {
            // The old script owned the camera. Its handle is no longer ours.
            self.camera.handle = 0;
            self.closing = true;
        }
        let current = req.filter(|r| {
            room == self.room
                && r.dealer == self.bay.dealer
                && r.dealer.in_showroom(pos, room)
                && crate::modsave::ready()
                && self.save == crate::modsave::generation()
        });
        self.closing |= current.is_none();
        // SAFETY: keep polling pinned tasks even if the player changes selection.
        unsafe {
            // Start the next model while the previous creation task is still pending.
            if self.pending.is_some()
                && !self.closing
                && let Some(r) = current
                && r.id != self.id
                && let Err(msg) = self.replace(image, r, now)
            {
                self.closing = true;
                report(msg.into());
            }
            if let Some(t) = &mut self.pending {
                let Some((car, status)) = poll(image, t.ptr, &mut t.holder, t.since, now) else {
                    return false;
                };
                self.pending = None;
                self.car = car;
                tracing::info!(
                    "showroom display: creation status {status}, closing={}",
                    self.closing
                );
                if !self.closing
                    && let Err(msg) = self.place_car(image)
                {
                    self.closing = true;
                    report(msg.into())
                }
            }
            if !self.closing
                && let Some(r) = current
                && (r.id != self.id || r.name != self.name || self.retiring)
            {
                match self.replace(image, r, now) {
                    Ok(false) => return false,
                    Ok(true) => {}
                    Err(msg) => {
                        self.closing = true;
                        report(msg.into());
                    }
                }
            } else if self.next.is_some() {
                self.cancel_next(image);
            }
            if !self.closing
                && let Err(msg) = self.advance(image, m.native, pos, now)
            {
                self.closing = true;
                report(msg.into())
            }
            if self.closing {
                return self.cleanup(image, now);
            }
            if self.car != [0; 2]
                && let Some(r) = current
            {
                let detail = self.detail.get_or_insert_with(|| Detail::new(now));
                if detail.ready(image, self.car, now, self.name) || self.camera.handle != 0 {
                    self.camera.draw(image, self.bay, r, now);
                    if !self.announced && self.camera.handle != 0 {
                        self.announced = true;
                        crate::shop_events::reply(format!("ready|{}|{}", self.id, self.name));
                        tracing::info!(
                            "showroom display: {} preview after {} ms, placed in {} ms, HD ready={}",
                            self.name,
                            now.saturating_sub(self.start),
                            detail.placed.saturating_sub(self.start),
                            detail.confirmed
                        );
                    }
                    if self.announced && self.warm != r.ahead.map(mm3) {
                        self.prefetch(image, r.ahead);
                    }
                }
            }
            false
        }
    }
}

/// # Safety
/// Called from rooms::step on the script hook. Only the maker touches the world.
pub(in crate::shoprooms) unsafe fn tick(
    image: usize,
    maker: Option<rooms::Maker>,
    thread: u32,
    me: Entity,
    pos: Point,
    now: u64,
) -> bool {
    if !crate::modaddr::in_dll() {
        return false;
    }
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let s = &mut *guard;
    if let Some((at, data)) = crate::shop_events::preview() {
        s.receive(at, &data);
    }
    if s.visit.is_none()
        && !Dealer::ALL
            .iter()
            .any(|dealer| rooms::dist(pos, dealer.desk()) <= 33.)
    {
        s.request = None;
        return false;
    }
    let req = s.current();
    if s.visit.is_none() && req.is_none_or(|r| r.id == s.last) {
        return false;
    }
    let Some(m) = maker else { return false };
    if now < DUE.load(Ordering::Relaxed) && s.visit.is_some() {
        return false;
    }
    if m.thread != thread {
        return true;
    }
    // SAFETY: valid player on the maker thread.
    unsafe {
        let room = call(image + INTERIOR_OF, &me)[0] as u32;
        if s.visit.is_none()
            && let Some(r) = req
        {
            s.last = r.id;
            match Visit::begin(image, pos, r, room, thread, now, &mut s.layout) {
                Ok(v) => s.visit = Some(v),
                Err(msg) => report(msg.into()),
            }
        }
        if let Some(v) = &mut s.visit {
            let finished = v.run(image, m, pos, room, req, now);
            if !v.fixed && v.blocked_since.is_some() && v.detail.is_none() {
                s.layout.blocked(v.save, v.bay.dealer);
            }
            // Capture the first successfully positioned preview before cleanup.
            // Rapid switches, cancellation and a blocked bay cannot erase it.
            if !v.closing && v.detail.is_some() && !v.camera.failed {
                s.layout.remember(
                    v.save,
                    stands::Stand {
                        bay: v.bay,
                        angle: v.camera.angle,
                        pitch: v.camera.pitch,
                        radius: v.camera.radius,
                    },
                );
            }
            s.last = v.id;
            if finished {
                crate::shop_events::reply(format!("closed|{}", v.id));
                tracing::info!("showroom display: session {} closed", v.id);
                s.visit = None;
            }
        }
    }
    let due = match &s.visit {
        Some(v) if v.closing => now + 20,
        Some(_) => now + 12,
        None => now + 24,
    };
    DUE.store(due, Ordering::Relaxed);
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocked_display_retries_only_transient_collisions() {
        assert!(!retry_stand(3, 0));
        assert!(retry_stand(5, 32));
        assert!(!retry_stand(5, 180));
        assert!(!retry_stand(6, 2500));
    }
    #[test]
    fn prefetch_only_accepts_a_distinct_model_from_this_dealer() {
        let msg = r#"{"order":"v3|1|5|primo|o|0|0|0|1:futo"}"#;
        assert_eq!(parse(msg).unwrap().ahead, Some("futo"));
        for key in ["primo", "xyz", "dodo", "futo:xyz"] {
            assert_eq!(parse(&msg.replace("futo", key)).unwrap().ahead, None);
        }
    }
    #[test]
    fn detail_waits_for_stable_readback_after_trim() {
        let mut d = Detail::new(1000);
        for (now, high) in [
            (1000, true),
            (1050, true),
            (1090, false),
            (1110, true),
            (1209, true),
        ] {
            d.observe(now, high);
            assert!(!d.visible);
        }
        d.observe(1210, true);
        assert!(d.visible && d.confirmed);
    }
    #[test]
    fn detail_timeout_is_bounded_and_new_model_waits_again() {
        let mut d = Detail::new(4000);
        d.observe(4239, false);
        assert!(!d.visible);
        d.observe(4240, false);
        assert!(d.visible && !d.confirmed);
        d.observe(6700, true);
        d.observe(6800, true);
        assert!(d.visible && d.confirmed);
        let replacement = Detail::new(7000);
        assert!(!replacement.visible && !replacement.confirmed);
    }
    #[test]
    fn camera_only_moves_on_manual_input() {
        let mut c = Camera {
            handle: 0,
            angle: 0.85,
            radius: 5.4,
            last: 0,
            ..Camera::default()
        };
        for n in 1..=600 {
            c.adjust(0, 0, n * 16);
        }
        assert_eq!((c.angle, c.radius), (0.85, 5.4));
        c.adjust(-60, 0, 9700);
        let moved = (c.angle, c.radius);
        assert!(moved.0 < 0.85 && moved.1 == 5.4);
        c.adjust(0, 0, 50000);
        assert_eq!((c.angle, c.radius), moved);
    }
    #[test]
    fn analog_orbit_is_frame_independent_and_settles() {
        let run = |input, step: u64| {
            let mut c = Camera {
                radius: 5.4,
                ..Camera::default()
            };
            for i in 1..=1000 / step {
                c.adjust(input, 0, i * step);
            }
            c
        };
        let mut fast = run(100, 20);
        assert!((fast.angle - run(100, 10).angle).abs() < 0.0001);
        assert!((fast.angle - 4. * run(25, 20).angle).abs() < 0.0001);
        let before = fast.angle;
        for i in 1..=30 {
            fast.adjust(0, 0, 1000 + i * 16);
        }
        assert!(fast.angle - before < 0.08 && fast.angle > before);
        let stopped = fast.angle;
        fast.adjust(0, 0, 1500);
        assert_eq!(fast.angle, stopped);
    }
    #[test]
    fn orbit_keeps_target_distance_and_respects_floor_and_walls() {
        let mut c = Camera {
            radius: 5.4,
            ..Camera::default()
        };
        for i in 1..=150 {
            c.adjust(100, 100, i * 16);
        }
        assert_eq!(c.pitch, 55f32.to_radians());
        assert_eq!(c.radius, 5.4);
        let at = [5., 8., 0.82];
        assert!((rooms::dist(at, c.eye(at, c.radius)) - c.radius).abs() < 0.00001);
        for i in 151..=320 {
            c.adjust(-100, -100, i * 16);
        }
        assert_eq!(c.radius, 5.4);
        assert!(c.eye(at, c.radius)[2] > 0.4);
        assert_eq!(c.clearance(5., None, 0.02), 5.);
        assert_eq!(c.clearance(5.5, None, 0.02), 5.5);
        assert_eq!(c.clearance(5., Some(2.), 0.02), 1.75);
        let leaving = c.clearance(5., None, 0.02);
        assert!(leaving > 1.75 && leaving < 5.);
    }
    #[test]
    fn analog_inspections_are_bounded_and_distinct_from_orders() {
        let msg = r#"{"order":"v3|3|9|futo|o|-15|44|-100|5"}"#;
        let r = parse(msg).unwrap();
        assert_eq!((r.turn, r.pitch), (-15, 44));
        for bad in [
            msg.replace("-15", "-101"),
            msg.replace("44", "101"),
            msg.replace("-100", "-128"),
            msg.replace("|44", ""),
            msg.replace("|o|", "|x|"),
            msg.replace("v3", "v1"),
        ] {
            assert!(parse(&bad).is_none());
        }
    }
    #[test]
    fn motorcycles_have_closer_framing() {
        for radius in [3.2, 5.4, 7.8] {
            let car = framing("primo", radius);
            for &name in crate::shop::showroom::MOTORCYCLES {
                let bike = framing(name, radius);
                assert!(bike.0 < car.0 && bike.0 > 1.8 && bike.1 < car.1);
                assert_eq!(framing("primo", radius), (radius, 0.82));
            }
        }
        assert!(parse(r#"{"order":"v2|5|100|sanchez|o|0|0|1"}"#).is_some());
        assert!(parse(r#"{"order":"v2|5|100|carbonrs|o|0|0|1"}"#).is_none());
    }
    #[test]
    fn inspection_protocol() {
        for &n in Dealer::Marlin.models() {
            let msg = format!("{{\"order\":\"v2|3|9|{n}|o|-1|1|5\"}}");
            let r = parse(&msg).unwrap();
            assert!(r.turn == -60 && r.name == n);
            assert!(parse(&msg.replace("|o|", "|w|")).is_none());
            for bad in [
                msg.replace("|o|", "|x|"),
                msg.replace("|9|", "|0|"),
                msg.replace(n, "banshee"),
                msg.replace("-1", "9"),
                msg.replace("v2", "v1"),
                msg.replace("|5", "|5|0"),
            ] {
                assert!(parse(&bad).is_none());
            }
        }
        assert!(parse(r#"{"order":"v1|1|2|primo|1800"}"#).is_none());
    }
    #[test]
    fn lease_ends_on_exit_purchase_or_missing_heartbeat() {
        let mut s = Control::default();
        for data in ["v3|3|9|futo|x|0|0|0|2", "v1|4|2|futo|3200"] {
            s.receive(Instant::now(), "v3|3|9|futo|o|0|0|0|1");
            let (_, r) = s.request.unwrap();
            assert!(s.current().is_some());
            let moving = Request {
                turn: 32,
                pitch: -55,
                ..r
            };
            s.request = Some((Instant::now() - Duration::from_millis(500), moving));
            assert_eq!(s.current(), Some(r));
            s.request = Some((Instant::now() - LEASE, r));
            assert!(s.current().is_none());
            s.request = Some((Instant::now(), r));
            s.receive(Instant::now(), data);
            assert!(s.current().is_none());
        }
        s.receive(Instant::now() - LEASE, "v3|3|9|futo|o|0|0|0|1");
        assert!(s.current().is_none());
    }
    #[test]
    fn sunrise_previews_use_the_observed_interior_and_own_inventory() {
        let sunrise = Dealer::Sunrise;
        assert!(sunrise.in_showroom([-1627.09, -1796.99, 5.25], 635393));
        assert!(!sunrise.in_showroom(sunrise.desk(), 317185));
        assert!(!sunrise.in_showroom(Dealer::Marlin.desk(), 635393));
        assert!(!Dealer::Marlin.in_showroom(sunrise.desk(), 635393));
        assert_eq!(sunrise.models().len(), 25);
        for &model in sunrise.models() {
            let msg = format!(r#"{{"order":"v2|3|9|{model}|o|-1|1|5|sunrise"}}"#);
            let r = parse(&msg).unwrap();
            assert_eq!(r.dealer, sunrise);
            assert_eq!(r.name, model);
            assert!(parse(&msg.replace("|o|", "|x|")).is_none());
            assert!(parse(&msg.replace("sunrise", "sunrise|extra")).is_none());
            assert!(parse(&msg.replace("sunrise", "invalid")).is_none());
            assert!(parse(&msg.replace(model, "primo")).is_none());
        }
        assert_eq!(
            parse(r#"{"order":"v2|3|1|cliffhanger|o|0|0|1|sunrise"}"#)
                .unwrap()
                .dealer,
            sunrise
        );
        assert_eq!(
            parse(r#"{"order":"v2|3|1|cliffhanger|o|0|0|1"}"#)
                .unwrap()
                .dealer,
            Dealer::Marlin
        );
    }
    #[test]
    fn status_inventory_is_scoped_to_its_own_showroom() {
        let d = Dealer::Status;
        assert!(d.in_showroom([-588.12, 1476.54, 3.08], 389633));
        assert!(d.in_showroom([-587.6, 1457., 3.08], 389633));
        assert!(!d.in_showroom(d.desk(), 635393));
        assert!(!d.in_showroom(d.desk(), 0));
        assert!(!d.in_showroom(Dealer::Marlin.desk(), 389633));
        for &name in d.models() {
            let msg = format!(r#"{{"order":"v2|3|9|{name}|o|-1|1|5|status"}}"#);
            assert_eq!(parse(&msg).unwrap().dealer, d);
            assert!(parse(&msg.replace("|o|", "|x|")).is_none());
            assert!(parse(&msg.replace(name, "primo")).is_none());
        }
    }
    #[test]
    fn ubermacht_requires_an_interior_near_the_pin() {
        let d = Dealer::Ubermacht;
        for model in d.models() {
            let msg = format!(r#"{{"order":"v3|5|11|{model}|o|32|-2|18|9|uber"}}"#);
            assert_eq!(parse(&msg).unwrap().dealer, d);
            assert!(parse(&msg.replace(model, "primo")).is_none());
        }
        for (spec, hash) in [
            (0xe7812671, 0x4956e53afb9ae09a),
            (0x6f41c811, 0x460ae9e4bc7992d1),
            (0xaf9d338f, 0x98df87f7f6f8963d),
        ] {
            assert_eq!(rooms::vehicle_model(spec), Some(hash));
        }
        assert!(d.in_showroom(d.desk(), 123));
        assert!(!d.in_showroom(d.desk(), 0));
        assert!(!d.in_showroom(d.desk(), u32::MAX));
        assert!(!d.in_showroom(Dealer::Sunrise.desk(), 123));
        assert_eq!(
            d.models(),
            &["cypher", "sentinelclassic2", "zion2", "reblagts", "fcr"]
        );
    }
    #[test]
    fn candidates_and_footprint() {
        for dealer in Dealer::ALL {
            let desk = dealer.desk();
            for k in 0..BAYS {
                let b = Bay::candidate(dealer, k, -1.3, desk[2]);
                assert!((4.7..11.6).contains(&rooms::dist(b.p, desk)));
                assert!(b.centered(b.at(0., 0., 0.3)));
                assert!(!b.centered(b.at(0.2, 0., 0.3)));
                assert!(!b.centered(b.at(0., 0., 2.0)));
                assert!(b.overlaps(b.at(1.2, 2.5, 1.), 1.4, 3.));
                assert!(!b.overlaps(b.at(1.6, 0., 0.), 1.4, 3.));
                assert!(!b.overlaps(b.at(0., 3.1, 0.), 1.4, 3.));
            }
        }
    }
}
