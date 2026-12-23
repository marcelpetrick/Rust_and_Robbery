// SPDX-License-Identifier: GPL-3.0-or-later
//! Treasure chests of every mission, as authored data.
//!
//! The tutorial yard has no [`Layout`](super::Layout) of its own, so the
//! chests of all missions live here, looked up by [`chests`]. The rules of
//! a chest are in [`crate::chest`].

use std::f32::consts::PI;

use super::MissionId;
use crate::chest::{CREAK_LOUDNESS, Chest};
use crate::inventory::{FoodKind, ItemKind};
use crate::math::V3;

/// How a valuable lying in an open chest is drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Trinket {
    /// A heap of coins.
    #[default]
    Coins,
    /// A tied coin purse.
    Purse,
    /// A small cup, for jewellery and other fine things.
    Goblet,
}

/// Something lying in a chest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    /// Valuables.
    Loot {
        /// Display name.
        name: &'static str,
        /// Value in crowns.
        value: u32,
        /// How it is drawn in the chest.
        look: Trinket,
    },
    /// One portion of food.
    Food(FoodKind),
}

impl Content {
    /// The inventory item.
    pub fn item(self) -> ItemKind {
        match self {
            Self::Loot { name, value, .. } => ItemKind::Loot {
                name: name.to_owned(),
                value,
            },
            Self::Food(kind) => ItemKind::Food(kind),
        }
    }
}

/// How `item` is drawn: the look of the first valuable in `contents`
/// that becomes this item, else a heap of coins (food has its own models).
pub fn trinket(contents: &[Content], item: &ItemKind) -> Trinket {
    contents
        .iter()
        .find_map(|c| match c {
            Content::Loot { look, .. } if c.item() == *item => Some(*look),
            _ => None,
        })
        .unwrap_or_default()
}

/// A chest of a level.
#[derive(Debug, Clone, PartialEq)]
pub struct ChestDef {
    /// Stable id, unique over all missions.
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// Smallest corner of the box the chest fills.
    pub min: V3,
    /// Largest corner. The box is at least as wide (x) as it is deep (z).
    pub max: V3,
    /// Turn about +Y: `0` puts the lock on the south (+Z) side, `PI` on
    /// the north side. Only these two are allowed: the box is not turned.
    pub yaw: f32,
    /// Item id of the key, for a locked chest.
    pub key: Option<&'static str>,
    /// Loudness of the lid yanked open by someone standing.
    pub creak: f32,
    /// What the player notices when the lid is up and something is inside.
    pub note: &'static str,
    /// Contents, top first.
    pub contents: Vec<Content>,
}

impl ChestDef {
    /// The chest in its starting state.
    pub fn chest(&self) -> Chest {
        let chest = Chest::new(
            self.id,
            self.contents.iter().map(|c| c.item()).collect(),
            self.creak,
        );
        match self.key {
            Some(key) => chest.locked(key),
            None => chest,
        }
    }

    /// Width, height and depth.
    pub fn size(&self) -> V3 {
        self.max - self.min
    }

    /// Middle of the bottom face.
    pub fn base(&self) -> V3 {
        V3::new(
            self.min.x.midpoint(self.max.x),
            self.min.y,
            self.min.z.midpoint(self.max.z),
        )
    }
}

fn def(
    id: &'static str,
    name: &'static str,
    min: [f32; 3],
    max: [f32; 3],
    yaw: f32,
    note: &'static str,
    contents: Vec<Content>,
) -> ChestDef {
    ChestDef {
        id,
        name,
        min: V3::new(min[0], min[1], min[2]),
        max: V3::new(max[0], max[1], max[2]),
        yaw,
        key: None,
        creak: CREAK_LOUDNESS,
        note,
        contents,
    }
}

const fn loot(name: &'static str, value: u32, look: Trinket) -> Content {
    Content::Loot { name, value, look }
}

/// The chests of a mission.
pub fn chests(id: MissionId) -> Vec<ChestDef> {
    match id {
        MissionId::Tutorial => vec![def(
            "shed_chest",
            "Benedikt's chest",
            [-16.9, 0.0, -14.6],
            [-15.9, 0.6, -14.05],
            0.0,
            "A note in Benedikt's hand: 'EMERGENCY BREAD. Not for apprentices. This means you.'",
            vec![
                Content::Food(FoodKind::Bread),
                loot("Benedikt's Rainy-Day Coins", 8, Trinket::Coins),
            ],
        )],
        MissionId::Mansion => vec![
            ChestDef {
                key: Some("strongbox_key"),
                creak: 1.3,
                ..def(
                    "study_strongbox",
                    "Fuchs's Strongbox",
                    [9.6, 3.5, -7.1],
                    [10.8, 4.05, -6.6],
                    0.0,
                    "A ring, a purse and a list titled 'People Who Owe Me'. You are not on it. Yet.",
                    vec![
                        loot("Signet Ring of Albrecht Fuchs", 75, Trinket::Goblet),
                        loot("Purse of Gold Crowns", 60, Trinket::Purse),
                    ],
                )
            },
            ChestDef {
                creak: 0.8,
                ..def(
                    "linen_chest",
                    "Linen Chest",
                    [7.0, 3.5, 6.7],
                    [8.0, 4.0, 7.15],
                    PI,
                    "Linen, lavender and a nightcap embroidered 'A.F.'. Burglary smells lovely today.",
                    vec![
                        loot("Embroidered Nightcap", 15, Trinket::Coins),
                        loot("Lavender Sachets", 5, Trinket::Coins),
                    ],
                )
            },
        ],
        MissionId::Warehouse => vec![ChestDef {
            creak: 1.1,
            ..def(
                "toll_chest",
                "Toll Chest",
                [5.0, 4.0, -11.05],
                [6.0, 4.7, -10.05],
                0.0,
                "Toll money, sorted by ship. One compartment is labelled 'Mine'. It is the fullest.",
                vec![
                    loot("Harbour Tolls", 45, Trinket::Coins),
                    loot("Captain's Gold Tooth", 20, Trinket::Goblet),
                ],
            )
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::layout;
    use crate::campaign::layout::{ItemRole, PieceKind};
    use crate::chest::ChestState;
    use crate::inventory::KeyId;
    use std::collections::BTreeSet;

    fn ids(id: MissionId) -> Vec<&'static str> {
        chests(id).iter().map(|c| c.id).collect()
    }

    fn value(def: &ChestDef) -> u32 {
        def.contents
            .iter()
            .map(|c| match c {
                Content::Loot { value, .. } => *value,
                Content::Food(_) => 0,
            })
            .sum()
    }

    #[test]
    fn every_mission_has_its_chests() {
        assert_eq!(ids(MissionId::Tutorial), vec!["shed_chest"]);
        assert_eq!(
            ids(MissionId::Mansion),
            vec!["study_strongbox", "linen_chest"]
        );
        assert_eq!(ids(MissionId::Warehouse), vec!["toll_chest"]);
        let all: Vec<&str> = MissionId::ALL.into_iter().flat_map(ids).collect();
        let unique: BTreeSet<&str> = all.iter().copied().collect();
        assert_eq!(unique.len(), all.len(), "chest ids are unique");
        let values: Vec<u32> = MissionId::ALL
            .into_iter()
            .flat_map(chests)
            .map(|c| value(&c))
            .collect();
        assert_eq!(values, vec![8, 135, 20, 65]);
    }

    #[test]
    fn benedikts_chest_holds_bread_and_coins() {
        let shed = &chests(MissionId::Tutorial)[0];
        assert_eq!(shed.name, "Benedikt's chest");
        assert!(shed.note.contains("EMERGENCY BREAD"));
        let chest = shed.chest();
        assert_eq!(chest.state, ChestState::Closed);
        assert_eq!(
            chest.contents,
            vec![
                ItemKind::Food(FoodKind::Bread),
                ItemKind::Loot {
                    name: "Benedikt's Rainy-Day Coins".to_owned(),
                    value: 8
                }
            ]
        );
        assert!((chest.creak - CREAK_LOUDNESS).abs() < 1e-6);
        assert!(shed.key.is_none());
        // It stands in the shed, by the north wall, the lock to the south.
        assert!(shed.yaw.abs() < 1e-6);
        assert!((shed.base() - V3::new(-16.4, 0.0, -14.325)).len() < 1e-5);
        let size = shed.size();
        assert!((size.x - 1.0).abs() < 1e-5);
        assert!((size.y - 0.6).abs() < 1e-5);
        assert!((size.z - 0.55).abs() < 1e-5);
    }

    #[test]
    fn the_study_strongbox_is_locked_with_the_bedroom_key() {
        let mansion = chests(MissionId::Mansion);
        let strongbox = mansion[0].chest();
        assert_eq!(
            strongbox.state,
            ChestState::Locked {
                key: KeyId("strongbox_key".to_owned())
            }
        );
        assert!((strongbox.creak - 1.3).abs() < 1e-6);
        let linen = mansion[1].chest();
        assert_eq!(linen.state, ChestState::Closed);
        assert!((linen.creak - 0.8).abs() < 1e-6);
        assert!((mansion[1].yaw - PI).abs() < 1e-6, "lock towards the room");
    }

    #[test]
    fn mission_chests_stand_on_floors_and_their_keys_exist() {
        for (mission, rooms) in [
            (MissionId::Mansion, vec!["study", "maids_room"]),
            (MissionId::Warehouse, vec!["office"]),
        ] {
            let l = layout(mission).unwrap();
            // A chest without a room here would be left out of the check.
            assert_eq!(chests(mission).len(), rooms.len(), "{mission}");
            for (def, room) in chests(mission).iter().zip(rooms) {
                let floor = l.piece(room).unwrap();
                assert!(matches!(floor.kind, PieceKind::Floor(_)), "{room}");
                let base = def.base();
                assert!(floor.covers_xz(base.x, base.z), "{} in {room}", def.id);
                assert!(
                    (def.min.y - floor.max.y).abs() < 1e-6,
                    "{} on the floor",
                    def.id
                );
                let size = def.size();
                assert!(size.x >= size.z, "{}", def.id);
                assert!(size.y > 0.3, "{}", def.id);
                let (lo, hi) = (l.bounds.min, l.bounds.max);
                assert!(lo.x < base.x, "{}", def.id);
                assert!(base.x < hi.x, "{}", def.id);
                assert!(lo.z < base.z, "{}", def.id);
                assert!(base.z < hi.z, "{}", def.id);
                if let Some(key) = def.key {
                    assert_eq!(l.item(key).map(|i| i.role), Some(ItemRole::Key));
                }
            }
        }
    }

    #[test]
    fn every_chest_faces_south_or_north() {
        // The box is authored axis-aligned with the width along x; a
        // quarter turn would need the half-extents swapped.
        for def in MissionId::ALL.into_iter().flat_map(chests) {
            assert!(
                def.yaw.abs() < 1e-6 || (def.yaw - PI).abs() < 1e-6,
                "{} yaw {}",
                def.id,
                def.yaw
            );
        }
    }

    #[test]
    fn the_toll_chest_fills_the_warehouse_strongbox_solid() {
        // The level blocks the strongbox box; the chest must sit exactly
        // there, or the player walks into its lid or through its body.
        let l = layout(MissionId::Warehouse).unwrap();
        let solid = l.piece("strongbox").unwrap();
        let toll = &chests(MissionId::Warehouse)[0];
        assert_eq!(toll.id, "toll_chest");
        assert!((toll.min - solid.min).len() < 1e-6, "{:?}", toll.min);
        assert!((toll.max - solid.max).len() < 1e-6, "{:?}", toll.max);
    }

    #[test]
    fn valuables_carry_their_look() {
        let mansion = chests(MissionId::Mansion);
        let strongbox = &mansion[0].contents;
        assert_eq!(trinket(strongbox, &strongbox[0].item()), Trinket::Goblet);
        assert_eq!(trinket(strongbox, &strongbox[1].item()), Trinket::Purse);
        let shed = &chests(MissionId::Tutorial)[0].contents;
        assert_eq!(trinket(shed, &shed[1].item()), Trinket::Coins);
        assert_eq!(trinket(shed, &shed[0].item()), Trinket::Coins, "food");
        let toll = &chests(MissionId::Warehouse)[0].contents;
        assert_eq!(trinket(toll, &toll[1].item()), Trinket::Goblet);
        // A thing the chest never held looks like coins.
        let stranger = ItemKind::Loot {
            name: "Purse of Gold Crowns".to_owned(),
            value: 1,
        };
        assert_eq!(trinket(strongbox, &stranger), Trinket::Coins);
        // The look comes from the data, not from words in the name.
        let odd = [loot("Geldbeutel 👛", 7, Trinket::Purse)];
        assert_eq!(trinket(&odd, &odd[0].item()), Trinket::Purse);
    }

    #[test]
    fn contents_become_items() {
        assert_eq!(
            Content::Food(FoodKind::Cheese).item(),
            ItemKind::Food(FoodKind::Cheese)
        );
        assert_eq!(
            loot("Goldzahn 🦷", 20, Trinket::Goblet).item(),
            ItemKind::Loot {
                name: "Goldzahn 🦷".to_owned(),
                value: 20
            }
        );
    }
}
