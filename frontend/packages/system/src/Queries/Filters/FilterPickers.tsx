import React, { useEffect } from 'react';
import Autocomplete from '@mui/material/Autocomplete';
import TextField from '@mui/material/TextField';
import {
  BasicTextInput,
  Box,
  FilterSelectionInput,
  FilterTypeNode,
  Select,
  Typography,
  useNotification,
  useTranslation,
} from '@notify-frontend/common';
import {
  NotificationFilterRowFragment,
  useNotificationFilterOptions,
} from '../api';

/** Picks for one filter; `all` is worked out again when it runs */
export interface FilterPick {
  all: boolean;
  values: string[];
}

/** The same lookback choices as the server (and the Grafana plugin) */
export const LOOKBACK_OPTIONS: { value: string; label: string }[] = [
  { value: '1d', label: '1 day' },
  { value: '2d', label: '2 days' },
  { value: '3d', label: '3 days' },
  { value: '1w', label: '1 week' },
  { value: '2w', label: '2 weeks' },
  { value: '4w', label: '4 weeks' },
  { value: '3M', label: '3 months' },
  { value: '6M', label: '6 months' },
  { value: '1y', label: '1 year' },
];
export const DEFAULT_LOOKBACK = '3M';

/** Start of the lookback period counted back from `to` */
export const lookbackStart = (code: string, to: Date): Date => {
  const d = new Date(to);
  const days: Record<string, number> = {
    '1d': 1,
    '2d': 2,
    '3d': 3,
    '1w': 7,
    '2w': 14,
    '4w': 28,
  };
  const months: Record<string, number> = { '3M': 3, '6M': 6, '1y': 12 };
  if (days[code]) d.setDate(d.getDate() - days[code]!);
  else if (months[code]) d.setMonth(d.getMonth() - months[code]!);
  return d;
};

/** True if the SQL uses the key, e.g. {{ store_ids }} or {{ period_from }} (as the server does) */
export const usesKey = (sql: string, key: string): boolean =>
  sql
    .split('{{')
    .slice(1)
    .some(part => {
      const name = part.trimStart().match(/^[A-Za-z0-9_]*/)?.[0] ?? '';
      return [key, `${key}_from`, `${key}_to`, `${key}_labels`].includes(name);
    });

/** Filters the chosen queries use, plus the filters that narrow them, parents first */
/** Filters whose key a list filter's options query uses, as the server works it out */
export const parentsOf = (
  f: NotificationFilterRowFragment,
  among: NotificationFilterRowFragment[]
) =>
  f.filterType === FilterTypeNode.List
    ? among.filter(o => o.id !== f.id && usesKey(f.optionsQuery, o.key))
    : [];

/** Filters some SQL uses, plus the ones their options queries use; those first */
export const applicableFilters = (
  filters: NotificationFilterRowFragment[],
  queriesSql: string[],
  splitByFilterId: string | null
): NotificationFilterRowFragment[] => {
  const wanted = new Set(
    filters
      .filter(f => queriesSql.some(sql => usesKey(sql, f.key)))
      .map(f => f.id)
  );
  if (splitByFilterId) wanted.add(splitByFilterId);
  let added = true;
  while (added) {
    added = false;
    for (const f of filters.filter(f => wanted.has(f.id))) {
      for (const p of parentsOf(f, filters)) {
        if (!wanted.has(p.id)) {
          wanted.add(p.id);
          added = true;
        }
      }
    }
  }
  const pending = filters.filter(f => wanted.has(f.id));
  const ordered: NotificationFilterRowFragment[] = [];
  const placed = new Set<string>();
  while (ordered.length < pending.length) {
    const before = ordered.length;
    for (const f of pending) {
      if (placed.has(f.id)) continue;
      if (parentsOf(f, pending).every(p => placed.has(p.id))) {
        ordered.push(f);
        placed.add(f.id);
      }
    }
    if (ordered.length === before) break; // loop; the server reports it
  }
  return ordered;
};

/** Names filters fill in, so they're never asked for as typed parameters */
export const filterProvidedNames = (
  filters: NotificationFilterRowFragment[]
): Set<string> =>
  new Set(
    filters
      .flatMap(f => [f.key, `${f.key}_from`, `${f.key}_to`, `${f.key}_labels`])
      .concat(['filters'])
  );

const ALL: FilterPick = { all: true, values: [] };
const NONE: FilterPick = { all: false, values: [] };

/** Nothing picked yet means All, if the filter offers it */
const defaultPick = (f: NotificationFilterRowFragment) =>
  f.filterType === FilterTypeNode.List && !f.includeAll ? NONE : ALL;

/** One label + dropdown per filter in a row, like Grafana variables; parents narrow children */
export const FilterPickers = ({
  used,
  selections,
  onChange,
}: {
  used: NotificationFilterRowFragment[];
  selections: Record<string, FilterPick>;
  onChange: (selections: Record<string, FilterPick>) => void;
}) => {
  const selectionOf = (f: NotificationFilterRowFragment) =>
    selections[f.id] ?? defaultPick(f);
  const setSelection = (id: string, selection: FilterPick) =>
    onChange({ ...selections, [id]: selection });

  // What's picked for a filter's parents, for narrowing its options
  const ancestorSelections = (f: NotificationFilterRowFragment) => {
    const out: FilterSelectionInput[] = [];
    const pending = parentsOf(f, used);
    while (pending.length) {
      const parent = pending.pop() as NotificationFilterRowFragment;
      if (out.some(s => s.filterId === parent.id)) continue;
      out.push({ filterId: parent.id, ...selectionOf(parent) });
      pending.push(...parentsOf(parent, used));
    }
    return out;
  };

  return (
    <Box display="flex" flexWrap="wrap" gap={1} alignItems="center">
      {used.map(f => (
        <Box
          key={f.id}
          display="flex"
          alignItems="stretch"
          sx={{
            border: 1,
            borderColor: 'divider',
            borderRadius: '8px',
            overflow: 'hidden',
            backgroundColor: 'background.paper',
          }}
        >
          <Box
            display="flex"
            alignItems="center"
            paddingX={1.5}
            sx={{
              backgroundColor: 'background.menu',
              fontSize: '13px',
              fontWeight: 700,
              whiteSpace: 'nowrap',
            }}
          >
            {f.name}
          </Box>
          <Box display="flex" alignItems="center" paddingX={0.5}>
            {f.filterType === FilterTypeNode.List && (
              <ListFilterPicker
                filter={f}
                selection={selectionOf(f)}
                parentSelections={ancestorSelections(f)}
                onChange={s => setSelection(f.id, s)}
              />
            )}
            {f.filterType === FilterTypeNode.Lookback && (
              <LookbackPicker
                selection={selectionOf(f)}
                onChange={s => setSelection(f.id, s)}
              />
            )}
            {f.filterType === FilterTypeNode.Text && (
              <BasicTextInput
                value={selectionOf(f).values[0] ?? ''}
                onChange={e =>
                  setSelection(f.id, { all: false, values: [e.target.value] })
                }
              />
            )}
          </Box>
        </Box>
      ))}
    </Box>
  );
};

const ALL_OPTION = { value: '__all__', label: '' };

const ListFilterPicker = ({
  filter,
  selection,
  parentSelections,
  onChange,
}: {
  filter: NotificationFilterRowFragment;
  selection: FilterPick;
  parentSelections: FilterSelectionInput[];
  onChange: (selection: FilterPick) => void;
}) => {
  const t = useTranslation('system');
  const { warning } = useNotification();
  const {
    data: options,
    isError,
    error,
    isFetching,
  } = useNotificationFilterOptions(filter.id, parentSelections);
  const empty = filter.includeAll ? ALL : NONE;

  // All was picked before the filter stopped offering it
  useEffect(() => {
    if (selection.all && !filter.includeAll) onChange(NONE);
  }, [filter.includeAll, selection.all]);

  // Drop picks that are no longer inside what's picked for the parents
  useEffect(() => {
    if (!options || selection.all) return;
    const keep = selection.values.filter(v => options.some(o => o.value === v));
    const removed = selection.values.length - keep.length;
    if (removed > 0) {
      onChange(keep.length ? { all: false, values: keep } : empty);
      warning(
        t('message.picks-removed', { count: removed, name: filter.name })
      )();
    }
  }, [options]);

  if (isError) {
    return (
      <Typography
        sx={{
          color: 'error.main',
          fontSize: '12px',
          padding: 1,
          maxWidth: 400,
        }}
      >
        {(error as Error)?.message}
      </Typography>
    );
  }

  const all = {
    ...ALL_OPTION,
    label: `${t('label.all')}${options ? ` (${options.length})` : ''}`,
  };
  const choices = [...(filter.includeAll ? [all] : []), ...(options ?? [])];
  const picked = (options ?? []).filter(o =>
    selection.values.includes(o.value)
  );
  const isAll = selection.all && filter.includeAll;

  return (
    <Autocomplete
      multiple={filter.multiSelect}
      loading={isFetching}
      options={choices}
      value={
        filter.multiSelect
          ? isAll
            ? [all]
            : picked
          : isAll
          ? all
          : picked[0] ?? null
      }
      getOptionLabel={o => o.label}
      isOptionEqualToValue={(a, b) => a.value === b.value}
      disableCloseOnSelect={filter.multiSelect}
      disableClearable={filter.includeAll}
      limitTags={2}
      size="small"
      onChange={(_, value) => {
        const list = (Array.isArray(value) ? value : value ? [value] : []).map(
          v => v.value
        );
        const added = list[list.length - 1];
        // Picking All clears the rest; picking a value clears All
        if (added === ALL_OPTION.value) onChange(ALL);
        else {
          const values = list.filter(v => v !== ALL_OPTION.value);
          onChange(values.length ? { all: false, values } : empty);
        }
      }}
      renderInput={params => (
        <TextField
          {...params}
          variant="standard"
          placeholder={picked.length || isAll ? '' : t('label.pick')}
          InputProps={{ ...params.InputProps, disableUnderline: true }}
        />
      )}
      renderOption={(props, o) => (
        <li
          {...props}
          key={o.value}
          title={o === all ? t('label.all-including-later') : undefined}
        >
          {o.label}
        </li>
      )}
      sx={{ minWidth: 200, maxWidth: 520 }}
    />
  );
};

const LookbackPicker = ({
  selection,
  onChange,
}: {
  selection: FilterPick;
  onChange: (selection: FilterPick) => void;
}) => {
  const t = useTranslation('system');
  const code = selection.values[0] || DEFAULT_LOOKBACK;
  // A lookback is always needed; save the default if none was picked
  useEffect(() => {
    if (!selection.values[0])
      onChange({ all: false, values: [DEFAULT_LOOKBACK] });
  }, []);
  const now = new Date();
  return (
    <Box display="flex" alignItems="center" gap={1} paddingRight={1}>
      <Select
        value={code}
        onChange={e => onChange({ all: false, values: [e.target.value] })}
        options={LOOKBACK_OPTIONS}
      />
      <Typography sx={{ fontSize: '11px', color: 'gray.main' }}>
        {t('message.lookback-dates', {
          from: lookbackStart(code, now).toLocaleDateString(),
          to: now.toLocaleDateString(),
        })}
      </Typography>
    </Box>
  );
};
