//! Cache one verified preview bay per dealer. Only positions and camera
//! settings survive a visit. Existing vehicles stay under game control.
use super::*;

const HEADING: Addr = Addr(0x3c0_9ed0);
const SPEED: Addr = Addr(0x3c0_a900);
const MISSION: Addr = Addr(0x3c0_d820);

#[derive(Clone, Copy)]
pub(super) struct Stand {
    pub(super) bay: Bay,
    pub(super) angle: f32,
    pub(super) pitch: f32,
    pub(super) radius: f32,
}

unsafe fn stationary(image: usize, h: Entity, model: u64) -> bool {
    unsafe {
        h != [0; 2]
            && call(image + DOES_EXIST, &h)[0] & 255 != 0
            && call(image + rooms::GET_ENTITY_MODEL, &h)[0] == model
            && call(image + MISSION, &h)[0] & 255 == 0
            && (0.0..=0.03).contains(&f32::from_bits(call(image + SPEED, &h)[0] as u32))
    }
}
fn add_unique(list: &mut Vec<Bay>, b: Bay) {
    if !list.iter().any(|other| rooms::dist(b.p, other.p) < 0.6) {
        list.push(b);
    }
}

#[derive(Default)]
pub(super) struct Layout {
    save: u64,
    anchors: Vec<Bay>,
    uber_room: Option<u32>,
    fixed: [Option<Stand>; Dealer::ALL.len()],
}
impl Layout {
    pub(super) fn for_dealer(&mut self, save: u64, dealer: Dealer) -> Option<Stand> {
        if self.save != save {
            *self = Self {
                save,
                ..Self::default()
            };
        }
        self.fixed[dealer as usize]
    }

    pub(super) fn visit(&mut self, save: u64, dealer: Dealer, room: u32) -> Option<Stand> {
        let stand = self.for_dealer(save, dealer);
        if dealer == Dealer::Ubermacht && self.uber_room != Some(room) {
            self.fixed[dealer as usize] = None;
            self.uber_room = Some(room);
            return None;
        }
        stand
    }

    pub(super) fn blocked(&mut self, save: u64, dealer: Dealer) {
        if self.save == save {
            self.fixed[dealer as usize] = None;
        }
    }

    pub(super) fn remember(&mut self, save: u64, stand: Stand) {
        if self.save == save {
            let slot = &mut self.fixed[stand.bay.dealer as usize];
            if let Some(old) = slot {
                old.angle = stand.angle;
                old.pitch = stand.pitch;
                old.radius = stand.radius;
            } else {
                tracing::info!("showroom display: fixed bay {:?}", stand.bay);
                *slot = Some(stand);
            }
        }
    }

    fn options(&mut self, active: &[Bay]) -> Vec<Bay> {
        let mut bays = Vec::new();
        for &b in &self.anchors {
            if active.iter().all(|other| rooms::dist(other.p, b.p) > 3.) {
                add_unique(&mut bays, b);
            }
        }
        for &b in active {
            if self.anchors.len() < 16 {
                add_unique(&mut self.anchors, b);
            }
        }
        // Try gaps between stands before extending the row to either side.
        for (i, &a) in active.iter().enumerate() {
            for b in &active[..i] {
                if (8.5..=15.).contains(&rooms::dist(a.p, b.p)) {
                    add_unique(
                        &mut bays,
                        Bay {
                            p: std::array::from_fn(|j| (a.p[j] + b.p[j]) * 0.5),
                            ..a
                        },
                    );
                }
            }
        }
        for dx in [4.8, -4.8, 6., -6.] {
            for &a in active {
                add_unique(
                    &mut bays,
                    Bay {
                        p: a.at(dx, 0., 0.),
                        ..a
                    },
                );
            }
        }
        bays.truncate(40);
        bays
    }

    pub(super) unsafe fn scan(&mut self, image: usize, room: u32, pos: Point) -> Vec<Bay> {
        if [HEADING, SPEED, MISSION].iter().any(|&a| image + a == 0) {
            return Vec::new();
        }
        let dealer = Dealer::Status;
        let mut stands = Vec::new();
        // SAFETY: on the maker thread. Check the live handle and model before
        // reading a display. No world state is changed by the scan.
        unsafe {
            for (id, p, entry) in rooms::vehicles_near(image, dealer.desk(), 32.) {
                if id == 0 || (p[2] - dealer.desk()[2]).abs() > 2. || !inside(image, p, room) {
                    continue;
                }
                let h = rooms::entity_handle(image, entry);
                if !stationary(image, h, id) {
                    continue;
                }
                let (owner, item) = tie_of(image, h);
                if owner != 0 || item != [0; 4] {
                    continue;
                }
                if [u32::MAX, 0, 1, 2].into_iter().any(|seat| {
                    let ped = call(image + SEAT, &[h[0], h[1], u64::from(seat)]);
                    ped[0] != 0 || ped[1] != 0
                }) {
                    continue;
                }
                let yaw = f32::from_bits(call(image + HEADING, &h)[0] as u32);
                if !yaw.is_finite() {
                    continue;
                }
                let Some(z) = floor(image, p, dealer) else {
                    continue;
                };
                if !(-0.15..=1.8).contains(&(p[2] - z)) {
                    continue;
                }
                let bay = Bay {
                    dealer,
                    p: [p[0], p[1], z],
                    yaw,
                };
                stands.push(bay);
            }
        }
        stands.sort_by(|a, b| rooms::dist(a.p, pos).total_cmp(&rooms::dist(b.p, pos)));
        stands.truncate(8);
        self.options(&stands)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefer_vacated_stands_and_aligned_gaps_without_crossing_saves() {
        let a = Bay {
            dealer: Dealer::Status,
            p: [0., 0., 1.],
            yaw: 90.,
        };
        let b = Bay {
            p: [0., 10., 1.],
            ..a
        };
        let mut l = Layout::default();
        assert!(l.for_dealer(1, a.dealer).is_none());
        let gaps = l.options(&[a, b]);
        assert_eq!(gaps[0].p, [0., 5., 1.]);
        assert_eq!(gaps[0].yaw, a.yaw);
        assert!(gaps.iter().all(|c| c.p != a.p && c.p != b.p));
        assert_eq!(l.options(&[b])[0].p, a.p);
        assert!(l.for_dealer(2, a.dealer).is_none());
        assert!(l.options(&[]).is_empty());
    }
    #[test]
    fn one_bay_per_dealer_across_models_and_camera_changes() {
        let mut layout = Layout::default();
        for d in Dealer::ALL {
            assert!(layout.visit(7, d, 123).is_none());
            let bay = Bay::candidate(d, 1, 0., d.desk()[2]);
            layout.remember(
                7,
                Stand {
                    bay,
                    angle: 0.8,
                    pitch: 0.2,
                    radius: 5.4,
                },
            );
            for i in 0..d.models().len() {
                let other = Bay::candidate(d, i, 1.2, 0.);
                layout.remember(
                    7,
                    Stand {
                        bay: other,
                        angle: 1.2,
                        pitch: 0.45,
                        radius: 4.5,
                    },
                );
                let s = layout.for_dealer(7, d).unwrap();
                assert_eq!(s.bay.spawn(), bay.spawn());
                assert_eq!((s.angle, s.pitch, s.radius), (1.2, 0.45, 4.5));
            }
        }
        for d in Dealer::ALL {
            assert_eq!(layout.visit(7, d, 123).unwrap().bay.dealer, d);
        }
        layout.blocked(6, Dealer::Status);
        assert!(layout.for_dealer(7, Dealer::Status).is_some());
        layout.blocked(7, Dealer::Status);
        assert!(layout.for_dealer(7, Dealer::Status).is_none());
        assert!(layout.for_dealer(7, Dealer::Sunrise).is_some());
        assert!(layout.visit(7, Dealer::Ubermacht, 124).is_none());
        assert!(layout.for_dealer(8, Dealer::Status).is_none());
        layout.remember(
            7,
            Stand {
                bay: Bay::candidate(Dealer::Status, 0, 0., 0.),
                angle: 0.,
                pitch: 0.2,
                radius: 5.,
            },
        );
        assert!(layout.for_dealer(8, Dealer::Status).is_none());
    }
}
