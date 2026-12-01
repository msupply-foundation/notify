import React, { useEffect } from 'react';
import Autocomplete from '@mui/material/Autocomplete';
import TextField from '@mui/material/TextField';
import {
  BasicTextInput,
  Box,
  Checkbox,
  FilterSelectionInput,
  FilterTypeNode,
  Select,
  Typography,
  useNotification,
  useTranslation,
} from '@notify-frontend/common';
import {
  NotificationFilterRowFragment,
  NotificationQueryRowFragment,
  useNotificationFilterOptions,
  useNotificationFilters,
} from '../../../Queries/api';
import { FilterSelection, ScheduledNotification } from '../../types';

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
    for (const f of filters) {
      if (
        wanted.has(f.id) &&
        f.parentFilterId &&
        !wanted.has(f.parentFilterId)
      ) {
        wanted.add(f.parentFilterId);
        added = true;
      }
    }
  }
  const ordered: NotificationFilterRowFragment[] = [];
  const placed = new Set<string>();
  const pending = filters.filter(f => wanted.has(f.id));
  while (ordered.length < pending.length) {
    const before = ordered.length;
    for (const f of pending) {
      if (placed.has(f.id)) continue;
      if (!f.parentFilterId || placed.has(f.parentFilterId)) {
        ordered.push(f);
        placed.add(f.id);
      }
    }
    if (ordered.length === before) break; // loop; the server reports it
  }
  return ordered;
};

const ALL: FilterSelection = { all: true, values: [] };

interface ReportFiltersProps {
  draft: ScheduledNotification;
  onUpdate: (patch: Partial<ScheduledNotification>) => void;
  queries: NotificationQueryRowFragment[];
}

export const ReportFilters = ({
  draft,
  onUpdate,
  queries,
}: ReportFiltersProps) => {
  const t = useTranslation('system');
  const { data: filters } = useNotificationFilters();
  const queriesSql = queries
    .filter(q => draft.notificationQueryIds.includes(q.id))
    .map(q => q.query);
  const used = applicableFilters(
    filters ?? [],
    queriesSql,
    draft.splitByFilterId
  );
  if (!used.length) return null;

  const selectionOf = (id: string) => draft.filterSelections[id] ?? ALL;
  const setSelection = (id: string, selection: FilterSelection) =>
    onUpdate({
      filterSelections: { ...draft.filterSelections, [id]: selection },
    });

  // What's picked for a filter's parents, for narrowing its options
  const ancestorSelections = (f: NotificationFilterRowFragment) => {
    const out: FilterSelectionInput[] = [];
    let parentId = f.parentFilterId;
    while (parentId) {
      const parent = used.find(p => p.id === parentId);
      if (!parent) break;
      out.push({ filterId: parent.id, ...selectionOf(parent.id) });
      parentId = parent.parentFilterId;
    }
    return out;
  };

  const listFilters = used.filter(f => f.filterType === FilterTypeNode.List);

  return (
    <Box display="flex" flexDirection="column" gap={2}>
      <Typography sx={{ fontSize: '12px' }}>
        {t('message.report-filters-help')}
      </Typography>
      {used.map(f => (
        <Box key={f.id}>
          <Typography sx={{ fontSize: '12px', fontWeight: 700 }}>
            {f.name}
            {f.parentFilterId &&
              ` · ${t('label.narrowed-by')} ${
                used.find(p => p.id === f.parentFilterId)?.name ?? ''
              }`}
          </Typography>
          {f.filterType === FilterTypeNode.List && (
            <ListFilterPicker
              filter={f}
              selection={selectionOf(f.id)}
              parentSelections={ancestorSelections(f)}
              onChange={s => setSelection(f.id, s)}
            />
          )}
          {f.filterType === FilterTypeNode.Lookback && (
            <LookbackPicker
              selection={selectionOf(f.id)}
              onChange={s => setSelection(f.id, s)}
            />
          )}
          {f.filterType === FilterTypeNode.Text && (
            <BasicTextInput
              value={selectionOf(f.id).values[0] ?? ''}
              onChange={e =>
                setSelection(f.id, { all: false, values: [e.target.value] })
              }
            />
          )}
        </Box>
      ))}
      {draft.output === 'excel' && listFilters.length > 0 && (
        <Box>
          <Typography sx={{ fontSize: '12px', fontWeight: 700 }}>
            {t('label.split-tabs')}
          </Typography>
          <Select
            value={draft.splitByFilterId ?? ''}
            onChange={e =>
              onUpdate({ splitByFilterId: e.target.value || null })
            }
            options={[
              { value: '', label: t('label.no-split') },
              ...listFilters.map(f => ({
                value: f.id,
                label: t('label.split-by', { name: f.name }),
              })),
            ]}
          />
        </Box>
      )}
    </Box>
  );
};

const ListFilterPicker = ({
  filter,
  selection,
  parentSelections,
  onChange,
}: {
  filter: NotificationFilterRowFragment;
  selection: FilterSelection;
  parentSelections: FilterSelectionInput[];
  onChange: (selection: FilterSelection) => void;
}) => {
  const t = useTranslation('system');
  const { warning } = useNotification();
  const {
    data: options,
    isError,
    error,
    isFetching,
  } = useNotificationFilterOptions(filter.id, parentSelections);

  // Drop picks that are no longer inside what's picked for the parents
  useEffect(() => {
    if (!options || selection.all) return;
    const keep = selection.values.filter(v => options.some(o => o.value === v));
    const removed = selection.values.length - keep.length;
    if (removed > 0) {
      onChange({ all: keep.length === 0, values: keep });
      warning(
        t('message.picks-removed', { count: removed, name: filter.name })
      )();
    }
  }, [options]);

  if (isError) {
    return (
      <Typography sx={{ color: 'error.main', fontSize: '12px' }}>
        {(error as Error)?.message}
      </Typography>
    );
  }

  const picked = (options ?? []).filter(o =>
    selection.values.includes(o.value)
  );

  return (
    <Box display="flex" flexDirection="column" gap={0.5}>
      <Box display="flex" alignItems="center" gap={1}>
        <Checkbox
          id={`all-${filter.id}`}
          checked={selection.all}
          onClick={() =>
            onChange(
              selection.all
                ? { all: false, values: [] }
                : { all: true, values: [] }
            )
          }
        />
        <label htmlFor={`all-${filter.id}`}>
          {t('label.all-including-later')}
          {options && ` (${options.length})`}
        </label>
      </Box>
      {!selection.all && (
        <Autocomplete
          multiple={filter.multiSelect}
          loading={isFetching}
          options={options ?? []}
          value={filter.multiSelect ? picked : picked[0] ?? null}
          getOptionLabel={o => o.label}
          isOptionEqualToValue={(a, b) => a.value === b.value}
          disableCloseOnSelect={filter.multiSelect}
          onChange={(_, value) => {
            const values = Array.isArray(value)
              ? value.map(v => v.value)
              : value
              ? [value.value]
              : [];
            onChange({ all: false, values });
          }}
          renderInput={params => (
            <TextField {...params} size="small" placeholder={filter.name} />
          )}
          sx={{ maxWidth: 600 }}
        />
      )}
    </Box>
  );
};

const LookbackPicker = ({
  selection,
  onChange,
}: {
  selection: FilterSelection;
  onChange: (selection: FilterSelection) => void;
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
    <Box display="flex" alignItems="center" gap={2}>
      <Select
        value={code}
        onChange={e => onChange({ all: false, values: [e.target.value] })}
        options={LOOKBACK_OPTIONS}
      />
      <Typography sx={{ fontSize: '12px' }}>
        {t('message.lookback-dates', {
          from: lookbackStart(code, now).toLocaleDateString(),
          to: now.toLocaleDateString(),
        })}
      </Typography>
    </Box>
  );
};
