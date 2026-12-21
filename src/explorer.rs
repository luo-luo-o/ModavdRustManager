//! Shared inventory projection and gallery geometry. A UI frame never needs to
//! scan, case-normalize or sort the entire collection just to display its viewport.
use super::{Filter, Row, State};
use std::{cmp::Ordering, collections::HashMap, ops::Range};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum SortOrder {
    #[default]
    IdAsc,
    IdDesc,
    NameAsc,
    NameDesc,
    StatusAsc,
    StatusDesc,
    EngineAsc,
    EngineDesc,
}

struct RowKey {
    number: Option<u64>,
    name: String,
    engine: String,
    state: State,
}

impl From<&Row> for RowKey {
    fn from(row: &Row) -> Self {
        Self {
            number: row.id.parse().ok(),
            name: row.name.to_lowercase(),
            engine: row.engine.to_lowercase(),
            state: row.state(),
        }
    }
}

fn state_order(state: State) -> u8 {
    match state {
        State::Offline => 0,
        State::Busy => 1,
        State::Online => 2,
        State::Unknown => 3,
    }
}

#[derive(Default)]
pub(super) struct ExplorerIndex {
    data_valid: bool,
    projection_valid: bool,
    raw_search: String,
    filter: Option<Filter>,
    sort: SortOrder,
    keys: Vec<RowKey>,
    ids: HashMap<String, usize>,
    visible: Vec<usize>,
    visible_at: Vec<Option<usize>>,
    #[cfg(test)]
    data_passes: usize,
    #[cfg(test)]
    projection_passes: usize,
}

impl ExplorerIndex {
    /// Call whenever the source rows change (including replacing a same-length list).
    pub(super) fn invalidate(&mut self) {
        self.data_valid = false;
        self.projection_valid = false;
    }

    pub(super) fn indices(
        &mut self,
        rows: &[Row],
        search: &str,
        filter: Filter,
        sort: SortOrder,
    ) -> &[usize] {
        if !self.data_valid || self.keys.len() != rows.len() {
            self.keys.clear();
            self.keys.extend(rows.iter().map(RowKey::from));
            self.ids.clear();
            self.ids.extend(
                rows.iter()
                    .enumerate()
                    .map(|(index, row)| (row.id.clone(), index)),
            );
            self.data_valid = true;
            self.projection_valid = false;
            #[cfg(test)]
            {
                self.data_passes += 1;
            }
        }

        let search = search.trim();
        if self.projection_valid
            && self.raw_search == search
            && self.filter == Some(filter)
            && self.sort == sort
        {
            return &self.visible;
        }
        self.raw_search.clear();
        self.raw_search.push_str(search);
        self.filter = Some(filter);
        self.sort = sort;

        let query = search.to_lowercase();
        let id_prefix = query.strip_prefix('#');
        self.visible.clear();
        self.visible
            .extend(
                self.keys
                    .iter()
                    .zip(rows)
                    .enumerate()
                    .filter_map(|(index, (key, row))| {
                        let state_matches = match filter {
                            Filter::All => true,
                            Filter::Online => key.state == State::Online,
                            Filter::Offline => key.state == State::Offline,
                        };
                        if !state_matches {
                            return None;
                        }
                        let matches_id = || match id_prefix {
                            Some(prefix) => !prefix.is_empty() && row.id.starts_with(prefix),
                            None => row.id.contains(&query),
                        };
                        (query.is_empty()
                            || matches_id()
                            || key.name.contains(&query)
                            || key.engine.contains(&query))
                        .then_some(index)
                    }),
            );
        let keys = &self.keys;
        let by_id = |a: usize, b: usize| {
            match (keys[a].number, keys[b].number) {
                (Some(a), Some(b)) => a.cmp(&b),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            }
            .then_with(|| rows[a].id.cmp(&rows[b].id))
        };
        self.visible.sort_unstable_by(|&a, &b| {
            let left = &keys[a];
            let right = &keys[b];
            let primary = match sort {
                SortOrder::IdAsc => by_id(a, b),
                SortOrder::IdDesc => by_id(b, a),
                SortOrder::NameAsc => left.name.cmp(&right.name),
                SortOrder::NameDesc => right.name.cmp(&left.name),
                SortOrder::StatusAsc => state_order(left.state).cmp(&state_order(right.state)),
                SortOrder::StatusDesc => state_order(right.state).cmp(&state_order(left.state)),
                SortOrder::EngineAsc => left.engine.cmp(&right.engine),
                SortOrder::EngineDesc => right.engine.cmp(&left.engine),
            };
            // Keep equal-key rows in ascending numeric ID order even when the
            // primary sort is descending. The original position is the last tie.
            primary.then_with(|| by_id(a, b)).then_with(|| a.cmp(&b))
        });

        self.visible_at.clear();
        self.visible_at.resize(rows.len(), None);
        for (position, &row) in self.visible.iter().enumerate() {
            self.visible_at[row] = Some(position);
        }
        self.projection_valid = true;
        #[cfg(test)]
        {
            self.projection_passes += 1;
        }
        &self.visible
    }

    /// Source row and display offset for a stable selection, without a linear scan.
    pub(super) fn locate(&self, id: &str) -> Option<(usize, usize)> {
        if !self.projection_valid {
            return None;
        }
        let &row = self.ids.get(id)?;
        Some((row, self.visible_at.get(row).copied().flatten()?))
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct GalleryLayout {
    pub(super) columns: usize,
    pub(super) card_width: f32,
    /// Item height, excluding the spacing set on the scroll area.
    pub(super) row_height: f32,
}

impl GalleryLayout {
    pub(super) const GAP: f32 = 10.0;
    pub(super) const PAD: f32 = 16.0;

    pub(super) fn for_width(width: f32) -> Self {
        Self::with_basis(width, width)
    }

    /// A distinct height basis can hold row heights steady between column breakpoints.
    pub(super) fn with_basis(width: f32, height_basis: f32) -> Self {
        let width = width.max(0.0);
        let inner = (width - 2.0 * Self::PAD).max(0.0);
        let columns = (((inner + Self::GAP) / (310.0 + Self::GAP)).floor() as usize).clamp(1, 5);
        let gaps = (columns - 1) as f32 * Self::GAP;
        let cell_width = (inner - gaps).max(0.0) / columns as f32;
        let height_cell = (height_basis - 2.0 * Self::PAD - gaps) / columns as f32;
        let preview_height = ((height_cell - 12.0) * (9.0 / 16.0)).clamp(148.0, 345.0);
        Self {
            columns,
            card_width: cell_width,
            row_height: preview_height + 97.0,
        }
    }

    pub(super) fn row_count(&self, len: usize) -> usize {
        len.div_ceil(self.columns)
    }

    pub(super) fn items_for_rows(&self, rows: Range<usize>, len: usize) -> Range<usize> {
        let start = rows.start.saturating_mul(self.columns).min(len);
        let end = rows.end.saturating_mul(self.columns).min(len);
        start..end.max(start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn row(id: usize, name: &str, engine: &str, online: bool) -> Row {
        Row {
            id: id.to_string(),
            name: name.into(),
            engine: engine.into(),
            status: if online { "online" } else { "offline" }.into(),
            running: Some(online),
            busy: String::new(),
            booted: Some(online),
            resolution: Some("1920×1080".into()),
            cpu: Some(4),
            memory_mb: Some(4096),
            fps: Some(60),
        }
    }

    fn fixture(n: usize) -> Vec<Row> {
        (0..n)
            .map(|i| {
                let group = if i % 8 == 0 { "Special" } else { "Daily" };
                let engine = if i % 3 == 0 { "next" } else { "classic" };
                row(i, &format!("实例 {group} {i:04}"), engine, i % 5 == 0)
            })
            .collect()
    }

    #[test]
    fn searches_case_insensitively_and_preserves_numeric_ties() {
        let rows = [
            row(10, "同名 Alpha", "Next", true),
            row(2, "同名 alpha", "Classic", true),
            row(0, "Beta", "Next", false),
        ];
        let mut index = ExplorerIndex::default();
        assert_eq!(
            index.indices(&rows, "", Filter::All, SortOrder::IdAsc),
            [2, 1, 0]
        );
        assert_eq!(
            index.indices(&rows, "", Filter::All, SortOrder::IdDesc),
            [0, 1, 2]
        );
        assert!(
            index
                .indices(&rows, " SAME ", Filter::All, SortOrder::IdAsc)
                .is_empty()
        );
        assert_eq!(
            index.indices(&rows, "  同名 ALPHA ", Filter::Online, SortOrder::NameDesc),
            [1, 0]
        );
        assert_eq!(index.locate("10"), Some((0, 1)));
        assert_eq!(index.locate("0"), None);
        assert_eq!(
            index.indices(&rows, "", Filter::All, SortOrder::NameAsc),
            [2, 1, 0]
        );
        assert_eq!(
            index.indices(&rows, "NeXt", Filter::Offline, SortOrder::EngineAsc),
            [2]
        );
        assert_eq!(
            index.indices(&rows, "#10", Filter::All, SortOrder::EngineDesc),
            [0]
        );
        assert_eq!(
            index.indices(&rows, "", Filter::All, SortOrder::StatusAsc),
            [2, 1, 0]
        );
        assert_eq!(
            index.indices(&rows, "", Filter::All, SortOrder::StatusDesc),
            [1, 0, 2]
        );
        assert_eq!(index.data_passes, 1);
    }

    #[test]
    fn no_projection_work_on_unchanged_repaints_or_selection_and_invalidate_rebuilds() {
        for n in [1000, 5000] {
            let mut rows = fixture(n);
            let mut cache = ExplorerIndex::default();
            let count = cache
                .indices(&rows, "special", Filter::Online, SortOrder::IdAsc)
                .len();
            // Every fortieth row is both Special (1/8) and online (1/5).
            assert_eq!(count, n.div_ceil(40));
            for _ in 0..1_000 {
                assert_eq!(
                    cache
                        .indices(&rows, "special", Filter::Online, SortOrder::IdAsc)
                        .len(),
                    count
                );
                assert_eq!(cache.locate("40"), Some((40, 1)));
            }
            assert_eq!(cache.projection_passes, 1);
            rows[40].name = "Renamed".into();
            cache.invalidate();
            assert_eq!(cache.locate("40"), None);
            assert_eq!(
                cache
                    .indices(&rows, "special", Filter::Online, SortOrder::IdAsc)
                    .len(),
                count - 1
            );
            assert_eq!(cache.locate("40"), None);
            assert_eq!(cache.data_passes, 2);
            assert_eq!(cache.projection_passes, 2);
        }
    }

    #[test]
    fn gallery_maps_only_requested_render_rows_even_at_scale() {
        let layout = GalleryLayout::for_width(1200.0);
        assert_eq!(layout.columns, 3);
        assert_eq!(GalleryLayout::for_width(661.0).columns, 1);
        assert_eq!(GalleryLayout::for_width(662.0).columns, 2);
        assert_eq!(GalleryLayout::for_width(2000.0).columns, 5);
        assert!((3.0 * layout.card_width + 52.0 - 1200.0).abs() < 0.001);
        assert_eq!(layout.row_count(0), 0);
        for n in [1000, 5000] {
            assert_eq!(layout.items_for_rows(100..104, n), 300..312);
            let last = layout.row_count(n) - 1;
            let range = layout.items_for_rows(last..last + 2, n);
            assert_eq!(range, last * layout.columns..n);
        }
        assert!(layout.items_for_rows(80..100, 0).is_empty());
        assert!(
            layout
                .items_for_rows(usize::MAX / 2..usize::MAX, 1)
                .is_empty()
        );
    }

    /// Algorithm-only release benchmark. Does not measure GPU painting, end-to-end
    /// input latency, platform startup, external CLI calls, or compare with Flutter.
    #[test]
    #[ignore = "run explicitly in a release build to report machine-local timing"]
    fn projection_latency() {
        fn quantiles(mut ns: Vec<u128>) -> (f64, f64) {
            ns.sort_unstable();
            let len = ns.len();
            (
                ns[len.div_ceil(2) - 1] as f64 / 1000.0,
                ns[(95 * len).div_ceil(100) - 1] as f64 / 1000.0,
            )
        }
        use std::hint::black_box;
        for size in [1000, 5000] {
            let rows = fixture(size);
            let mut index = ExplorerIndex::default();
            let mut cold = Vec::new();
            let mut changed = Vec::new();
            let mut resort = Vec::new();
            let mut cached = Vec::new();
            for _ in 0..80 {
                index.invalidate();
                let start = Instant::now();
                black_box(index.indices(black_box(&rows), "", Filter::All, SortOrder::IdAsc));
                cold.push(start.elapsed().as_nanos());
                let start = Instant::now();
                black_box(index.indices(black_box(&rows), "daily", Filter::All, SortOrder::IdAsc));
                changed.push(start.elapsed().as_nanos());
                let start = Instant::now();
                black_box(index.indices(
                    black_box(&rows),
                    "daily",
                    Filter::All,
                    SortOrder::NameDesc,
                ));
                resort.push(start.elapsed().as_nanos());
                let start = Instant::now();
                for _ in 0..100 {
                    black_box(index.indices(
                        black_box(&rows),
                        "daily",
                        Filter::All,
                        SortOrder::NameDesc,
                    ));
                }
                cached.push(start.elapsed().as_nanos() / 100);
            }
            let (c50, c95) = quantiles(cold);
            let (q50, q95) = quantiles(changed);
            let (s50, s95) = quantiles(resort);
            let (h50, h95) = quantiles(cached);
            println!(
                "rows={size}; p50/p95 in µs: reindex={c50:.2}/{c95:.2}, changed query={q50:.2}/{q95:.2}, sort change={s50:.2}/{s95:.2}, cached projection={h50:.3}/{h95:.3}"
            );
        }
    }
}
