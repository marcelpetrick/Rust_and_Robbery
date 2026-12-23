// SPDX-License-Identifier: GPL-3.0-or-later
//! Treasure chests: locked, closed, opening or open, and what lies inside.
//!
//! Opening is a stealth choice. Tapping the interact key yanks the lid up
//! in [`FAST_OPEN_SECS`] with a creak that guards hear. Holding the key
//! past [`HOLD_SECS`] eases the lid up over [`SLOW_OPEN_SECS`] without a
//! sound anyone else can hear. A locked chest needs its key; without it the
//! player gets a dry remark instead. On an open chest the first press takes
//! the top item and the next press takes everything else. Items that do
//! not fit (a full food stack) stay in the chest.
//!
//! The design is in `docs/design/chests.md`.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::inventory::{Inventory, InventoryError, ItemKind, KeyId};
use crate::math::V3;
use crate::stealth::{NoiseEvent, NoiseKind, Stance};

/// Seconds a tapped lid takes to swing open.
pub const FAST_OPEN_SECS: f32 = 0.8;
/// Seconds a held lid takes to swing open.
pub const SLOW_OPEN_SECS: f32 = 2.0;
/// Holding the key this long chooses the slow, quiet way.
pub const HOLD_SECS: f32 = 0.25;
/// Loudness of an ordinary lid yanked open by someone standing up.
pub const CREAK_LOUDNESS: f32 = 1.0;

/// What a locked chest says to someone without the key.
pub const LOCKED_LINE: &str = "Locked. Somewhere in this house a key is feeling very smug.";
/// What the player hears when the key turns.
pub const UNLOCKED_LINE: &str = "The key turns. The lock sighs like a disappointed uncle.";
/// What an empty chest says.
pub const EMPTY_LINE: &str = "Someone got here first. Possibly you.";

/// How a lid is being opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpenStyle {
    /// Tapped: quick and loud.
    Fast,
    /// Held: slow and silent.
    Slow,
}

impl OpenStyle {
    /// Seconds for the whole swing.
    pub fn seconds(self) -> f32 {
        match self {
            Self::Fast => FAST_OPEN_SECS,
            Self::Slow => SLOW_OPEN_SECS,
        }
    }
}

/// Where a chest is in its life.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ChestState {
    /// Locked; the key with this item id opens it.
    Locked {
        /// Item id of the key.
        key: KeyId,
    },
    /// Shut, not locked.
    Closed,
    /// The lid is swinging up.
    Opening {
        /// Share of the swing done, `0.0..1.0`.
        progress: f32,
        /// `None` while the key is still held and the choice is not made.
        style: Option<OpenStyle>,
    },
    /// The lid is up.
    Open,
}

impl ChestState {
    /// How far the lid is up, `0.0` shut to `1.0` open.
    pub fn lid(&self) -> f32 {
        match self {
            Self::Locked { .. } | Self::Closed => 0.0,
            Self::Opening { progress, .. } => *progress,
            Self::Open => 1.0,
        }
    }
}

/// Something that happened while the lid moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChestEvent {
    /// The key was let go early: the lid is yanked up with this noise.
    Yanked(NoiseEvent),
    /// The key was held: the lid eases up without a noise.
    Eased,
    /// The lid is fully up.
    Opened,
}

/// What pressing the interact key on a chest did.
#[derive(Debug, Clone, PartialEq)]
pub enum Press {
    /// Locked and no key.
    Refused,
    /// The key turned and the lid starts to move.
    Unlocked,
    /// The lid starts to move.
    Started,
    /// The lid is already moving.
    Busy,
    /// Items were taken.
    Took(Taken),
    /// Nothing inside.
    Empty,
}

/// The items taken by one press, and why others stayed behind.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Taken {
    /// Items now in the inventory, in chest order.
    pub items: Vec<ItemKind>,
    /// Why the items left behind did not fit.
    pub refused: Vec<InventoryError>,
}

/// Why one item could not be taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TakeError {
    /// No item at this index.
    NoSuchItem(usize),
    /// The lid is not open yet.
    NotOpen,
    /// The inventory refused it; it stays in the chest.
    Refused(InventoryError),
}

impl fmt::Display for TakeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchItem(i) => write!(f, "there is no item {i} in the chest"),
            Self::NotOpen => write!(f, "the chest is not open"),
            Self::Refused(e) => write!(f, "no room: {e}"),
        }
    }
}

impl std::error::Error for TakeError {}

/// Loudness of a lid yanked open: the chest's creak, halved when crouched.
pub fn creak_loudness(creak: f32, stance: Stance) -> f32 {
    creak * stance.loudness_factor()
}

/// One chest in the world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chest {
    /// Stable id, unique in the level.
    pub id: String,
    /// Locked, closed, opening or open.
    pub state: ChestState,
    /// What lies inside, top first.
    pub contents: Vec<ItemKind>,
    /// Loudness of the lid yanked open by someone standing.
    pub creak: f32,
    /// Something was taken since the lid opened: the next press takes all.
    pub picked: bool,
}

impl Chest {
    /// A closed, unlocked chest.
    pub fn new(id: &str, contents: Vec<ItemKind>, creak: f32) -> Self {
        Self {
            id: id.to_owned(),
            state: ChestState::Closed,
            contents,
            creak,
            picked: false,
        }
    }

    /// The same chest, locked with the key of this item id.
    #[must_use]
    pub fn locked(mut self, key: &str) -> Self {
        self.state = ChestState::Locked {
            key: KeyId(key.to_owned()),
        };
        self
    }

    /// Puts the lid of a damaged save file back between shut and open.
    pub(crate) fn repair(&mut self) {
        if let ChestState::Opening { progress, .. } = &mut self.state {
            *progress = progress.clamp(0.0, 1.0);
        }
    }

    /// The interact key went down on this chest. `has_key` tells whether
    /// the player holds a key; taken items go into `inventory`.
    pub fn press(&mut self, has_key: &dyn Fn(&KeyId) -> bool, inventory: &mut Inventory) -> Press {
        match &self.state {
            ChestState::Locked { key } => {
                if !has_key(key) {
                    return Press::Refused;
                }
                self.start();
                Press::Unlocked
            }
            ChestState::Closed => {
                self.start();
                Press::Started
            }
            ChestState::Opening { .. } => Press::Busy,
            ChestState::Open => self.take_next(inventory),
        }
    }

    fn start(&mut self) {
        self.state = ChestState::Opening {
            progress: 0.0,
            style: None,
        };
    }

    /// Moves the lid on by `dt` seconds. `held` tells whether the interact
    /// key is still down; `stance` and `pos` make the creak's noise.
    pub fn tick(&mut self, dt: f32, held: bool, stance: Stance, pos: V3) -> Option<ChestEvent> {
        let ChestState::Opening { progress, style } = &mut self.state else {
            return None;
        };
        let Some(chosen) = *style else {
            if !held {
                *style = Some(OpenStyle::Fast);
                return Some(ChestEvent::Yanked(NoiseEvent {
                    pos,
                    loudness: creak_loudness(self.creak, stance),
                    kind: NoiseKind::ChestLid,
                }));
            }
            *progress += dt / SLOW_OPEN_SECS;
            if *progress * SLOW_OPEN_SECS >= HOLD_SECS {
                *style = Some(OpenStyle::Slow);
                return Some(ChestEvent::Eased);
            }
            return None;
        };
        *progress += dt / chosen.seconds();
        if *progress < 1.0 {
            return None;
        }
        self.state = ChestState::Open;
        self.picked = false;
        Some(ChestEvent::Opened)
    }

    /// Takes the item at `index` into `inventory`.
    ///
    /// # Errors
    /// [`TakeError::NotOpen`] before the lid is up, [`TakeError::NoSuchItem`]
    /// for a bad index and [`TakeError::Refused`] when the inventory has no
    /// room; the item then stays in the chest.
    pub fn take(&mut self, index: usize, inventory: &mut Inventory) -> Result<ItemKind, TakeError> {
        if self.state != ChestState::Open {
            return Err(TakeError::NotOpen);
        }
        let item = self
            .contents
            .get(index)
            .ok_or(TakeError::NoSuchItem(index))?;
        inventory.add(item.clone()).map_err(TakeError::Refused)?;
        self.picked = true;
        Ok(self.contents.remove(index))
    }

    /// First press on an open chest: the top item. Later presses: the rest.
    fn take_next(&mut self, inventory: &mut Inventory) -> Press {
        if self.contents.is_empty() {
            return Press::Empty;
        }
        let count = if self.picked { self.contents.len() } else { 1 };
        self.picked = true;
        let mut taken = Taken::default();
        let mut kept = Vec::new();
        for (i, item) in std::mem::take(&mut self.contents).into_iter().enumerate() {
            if i >= count {
                kept.push(item);
                continue;
            }
            match inventory.add(item.clone()) {
                Ok(()) => taken.items.push(item),
                Err(e) => {
                    taken.refused.push(e);
                    kept.push(item);
                }
            }
        }
        self.contents = kept;
        Press::Took(taken)
    }
}

#[cfg(test)]
mod tests;
