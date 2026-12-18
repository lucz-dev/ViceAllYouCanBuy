//! Redeem a deed at its physical location. Berth, pad and home coordinates
//! adapted from PandaMart v6.5 (see CREDITS.md). Never clear a busy spot.
use super::*;
use crate::{
    modsave,
    shop::market::{Offer, result},
};
pub(crate) const IN_CAR: Addr = Addr(0x4bf_5e90);
const WATER: Addr = Addr(0x4a8_79a0);
const PIN: Addr = Addr(0x3e8_e980);
const UNPIN: Addr = Addr(0x3e9_2fc0);
const READY: Addr = Addr(0x3e8_bdf0);
const COLLISION: Addr = Addr(0x446_9e80);
const MOVE: Addr = Addr(0x3c1_3760);
const HEADING: Addr = Addr(0x3c1_3b80);
struct Job {
    offer: Offer,
    generation: u64,
    since: u64,
    model: u64,
    pin: u64,
    task: Option<(usize, [u64; 4], u64)>,
}
static JOB: Mutex<Option<Job>> = Mutex::new(None);
pub(super) fn waiting() -> bool {
    JOB.try_lock().is_ok_and(|j| j.is_some())
}
pub(crate) fn request(o: Offer, generation: u64, now: u64) -> bool {
    if !matches!(o.kind, "Home" | "Plane" | "Boat") {
        return false;
    }
    let Ok(mut job) = JOB.try_lock() else {
        return false;
    };
    if job.is_some() {
        return false;
    }
    *job = Some(Job {
        offer: o,
        generation,
        since: now,
        model: 0,
        pin: 0,
        task: None,
    });
    true
}
fn xyz(p: [f32; 4]) -> [f32; 3] {
    [p[0], p[1], p[2]]
}
fn door(out: [f32; 4], inside: [f32; 4], pos: [f32; 3]) -> Option<([f32; 4], bool)> {
    let (a, b) = (dist(pos, xyz(out)), dist(pos, xyz(inside)));
    if b < a && b < 3.0 {
        Some((out, false))
    } else if a < 3.0 {
        Some((inside, true))
    } else {
        None
    }
}
impl Job {
    // SAFETY: maker thread only, with the current live player and resolved addresses.
    unsafe fn step(
        &mut self,
        image: usize,
        native: usize,
        me: [u64; 2],
        pos: [f32; 3],
        now: u64,
    ) -> Option<&'static str> {
        let valid = modsave::ready() && self.generation == modsave::generation();
        unsafe {
            if let Some((task, holder, since)) = &mut self.task {
                let (entity, _) = poll(image, *task, holder, *since, now)?;
                if !valid || entity[0] == 0 {
                    return Some("Delivery failed");
                }
                let at = unplace(&call(image + GET_ENTITY_COORDS, &[entity[0], entity[1], 1]));
                let plane = self.offer.kind == "Plane";
                let destination = if plane {
                    [-4220.5, 5564., 108.15]
                } else {
                    [-1092.30, -2292.80, 0.]
                };
                if call(image + GET_ENTITY_MODEL, &entity)[0] != self.model
                    || !at.iter().all(|n| n.is_finite())
                    || dist(at, destination) > 8.
                {
                    return Some("Check the pickup point");
                }
                if plane {
                    call(image + ON_GROUND, &[entity[0], entity[1], 0, 0, 0]);
                }
                return Some("Your vehicle is ready");
            }
            if !valid
                || now > self.since + 8000
                || call(image + IN_CAR, &[me[0], me[1], 1, 0, 0])[0] & 255 != 0
            {
                return Some("Return on foot and retry");
            }
            let o = self.offer;
            if let Some(inside) = o.inside {
                if [PIN, UNPIN, READY, COLLISION, MOVE, HEADING, INTERIOR_AT]
                    .iter()
                    .any(|a| image + *a == 0)
                {
                    return Some("Door unavailable");
                }
                let Some((to, enter)) = door(o.point, inside, pos) else {
                    return Some("Stand by the front door");
                };
                let p = place(xyz(to));
                call(image + COLLISION, &p);
                if enter {
                    if self.pin == 0 {
                        let room = call(image + INTERIOR_AT, &p)[0] as i32;
                        if room <= 0 {
                            return Some("Interior unavailable");
                        }
                        self.pin = room as u64;
                        call(image + PIN, &[self.pin]);
                        return None;
                    }
                    if call(image + READY, &[self.pin])[0] & 255 == 0 {
                        return None;
                    }
                }
                call(image + MOVE, &[me[0], me[1], p[0], p[1], 0, 0, 0, 0, 0]);
                call(image + HEADING, &[me[0], me[1], f(to[3])]);
                return Some(if enter {
                    "Use Palma Realty at door to leave"
                } else {
                    "Outside"
                });
            }
            let boat = o.kind == "Boat";
            if dist(pos, xyz(o.point)) > if boat { 35. } else { 85. } {
                return Some(if boat {
                    "Go to Dalton Island marina"
                } else {
                    "Go to Northern Airfield"
                });
            }
            if [
                REQUEST_MODEL,
                MODEL_RELEASE,
                HAS_MODEL_LOADED,
                CREATE_VEHICLE,
                TASK_PIN,
                TASK_UNPIN,
                DOES_EXIST,
                ON_GROUND,
                GET_ENTITY_MODEL,
                GET_ENTITY_COORDS,
                ENTITY_HANDLE,
                VEHICLE_POOL_OWNER,
                PED_POOL,
                LOS_PROBE,
                SHAPE_RESULT,
                MODEL_DIMENSIONS,
                WATER,
            ]
            .iter()
            .any(|a| image + *a == 0)
                || !spawn_allowed(image)
            {
                return Some("Pickup unavailable");
            }
            if self.model == 0 {
                self.model = mm3(o.id);
                call(image + REQUEST_MODEL, &[self.model]);
                return None;
            }
            if call(image + HAS_MODEL_LOADED, &[self.model])[0] & 255 == 0 {
                return None;
            }
            let Some((min, max)) = measured_box(image, self.model, 45.) else {
                return Some("Unknown vehicle size");
            };
            let radius = ((max[0] - min[0]).hypot(max[1] - min[1]) * 0.5 + 1.5).max(4.);
            let (x, y, z, heading) = if boat {
                let p = place([-1092.30, -2292.80, 4.0]);
                let mut out = [0u64; 2];
                if call(image + WATER, &[p[0], p[1], out.as_mut_ptr() as u64])[0] & 255 == 0 {
                    return Some("No water at berth");
                }
                let z = f32::from_bits(out[0] as u32);
                if !z.is_finite() || z.abs() > 4.0 {
                    return Some("Check water level");
                }
                let (length, width, depth, top) = match o.id {
                    "seashark" => (3., 1.5, 1., 3.),
                    "marquis" => (12., 4., 3., 28.),
                    _ => (7., 3., 1.8, 5.),
                };
                for dx in [-width, 0., width] {
                    for dy in [-length, 0., length] {
                        let (u, v) = (-1092.30 + dx, -2292.80 + dy);
                        let Some((_, hit)) = ray(image, [u, v, z + top], [u, v, z - 50.], 1) else {
                            return Some("Check berth depth");
                        };
                        if !hit[2].is_finite() || hit[2] > z - depth {
                            return Some("Berth obstructed");
                        }
                    }
                }
                (-1092.30, -2292.80, z, 0.)
            } else {
                let Some((_, p)) = ray(image, [-4220.5, 5564., 112.], [-4220.5, 5564., 105.], 1)
                else {
                    return Some("No runway surface");
                };
                if !p[2].is_finite() || (p[2] - 108.15).abs() > 1.5 {
                    return Some("Check the runway");
                }
                if !(-6.0..0.0).contains(&min[2]) {
                    return Some("Unknown aircraft size");
                }
                for i in 0..12 {
                    let (s, c) = (std::f32::consts::TAU * i as f32 / 12.).sin_cos();
                    let (u, v) = (-4220.5 + c * radius, 5564. + s * radius);
                    let Some((_, floor)) = ray(image, [u, v, p[2] + 10.], [u, v, p[2] - 3.], 1)
                    else {
                        return Some("Runway unavailable");
                    };
                    if !floor[2].is_finite() || (floor[2] - p[2]).abs() > 0.65 {
                        return Some("Runway obstructed");
                    }
                }
                (-4220.5, 5564., p[2], 270.)
            };
            let at = [x, y, z];
            if dist(pos, at) < radius
                || read_u64(image + VEHICLE_POOL_OWNER)
                    .and_then(|v| pool_from(VEHICLE_POOL_OWNER.0, v as usize))
                    .is_none()
                || read_u64(image + PED_POOL)
                    .and_then(|v| pool_from(PED_POOL.0, v as usize))
                    .is_none()
                || vehicles_near(image, at, 250.)
                    .iter()
                    .any(|(m, p, _)| *m == self.model || dist(at, *p) < radius + 2.)
                || !people_within(image, at, radius).is_empty()
            {
                return Some("Move away or clear the area");
            }
            let Some((task, holder)) = start_vehicle(
                image,
                native,
                self.model,
                [x, y, if boat { z } else { z - min[2] - 0.35 }, heading],
            ) else {
                return Some("Pickup failed");
            };
            self.task = Some((task, holder, now));
            None
        }
    }
}
pub(super) unsafe fn tick(image: usize, native: usize, me: [u64; 2], pos: [f32; 3], now: u64) {
    let Ok(mut guard) = JOB.try_lock() else {
        return;
    };
    let Some(j) = guard.as_mut() else { return };
    unsafe {
        if let Some(msg) = j.step(image, native, me, pos, now) {
            if j.model != 0 {
                call(image + MODEL_RELEASE, &[j.model]);
            }
            if j.pin != 0 {
                call(image + UNPIN, &[j.pin]);
            }
            result(msg);
            *guard = None;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn close_doors_choose_nearest() {
        let a = [0.; 4];
        let b = [0., 2., 0., 0.];
        assert_eq!(door(a, b, [0., 0.1, 0.]), Some((b, true)));
        assert_eq!(door(a, b, [0., 1.9, 0.]), Some((a, false)));
        assert!(door(a, b, [10.; 3]).is_none());
    }
}
