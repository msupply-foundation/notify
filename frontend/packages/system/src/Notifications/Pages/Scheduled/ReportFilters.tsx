import React from 'react';
import {
  Box,
  FilterTypeNode,
  Select,
  Typography,
  useTranslation,
} from '@notify-frontend/common';
import {
  NotificationFilterRowFragment,
  NotificationQueryRowFragment,
  useNotificationFilters,
} from '../../../Queries/api';
import {
  applicableFilters,
  FilterPickers,
} from '../../../Queries/Filters/FilterPickers';
import { useSqlRecipientLists } from '../../../Recipients/api';
import { ScheduledNotification } from '../../types';

export {
  applicableFilters,
  DEFAULT_LOOKBACK,
  LOOKBACK_OPTIONS,
  lookbackStart,
  usesKey,
} from '../../../Queries/Filters/FilterPickers';

/** The filters a report uses: its queries', its recipient lists', and the split */
export const useReportFilters = (
  draft: ScheduledNotification,
  queries: NotificationQueryRowFragment[]
) => {
  const { data: filters } = useNotificationFilters();
  const { data: sqlRecipientLists } = useSqlRecipientLists({ first: 1000 });
  const sql = queries
    .filter(q => draft.notificationQueryIds.includes(q.id))
    .map(q => q.query)
    .concat(
      (sqlRecipientLists?.nodes ?? [])
        .filter(l => draft.sqlRecipientListIds.includes(l.id))
        .map(l => l.query)
    );
  return applicableFilters(filters ?? [], sql, draft.splitByFilterId);
};

/** Filter dropdowns in a row, like Grafana variables */
export const ReportFilterBar = ({
  draft,
  onUpdate,
  used,
}: {
  draft: ScheduledNotification;
  onUpdate: (patch: Partial<ScheduledNotification>) => void;
  used: NotificationFilterRowFragment[];
}) =>
  used.length ? (
    <FilterPickers
      used={used}
      selections={draft.filterSelections}
      onChange={filterSelections => onUpdate({ filterSelections })}
    />
  ) : null;

/** Excel only: one tab per value of a list filter, or one per query */
export const ExcelTabsSelect = ({
  draft,
  onUpdate,
  used,
}: {
  draft: ScheduledNotification;
  onUpdate: (patch: Partial<ScheduledNotification>) => void;
  used: NotificationFilterRowFragment[];
}) => {
  const t = useTranslation('system');
  const listFilters = used.filter(f => f.filterType === FilterTypeNode.List);
  if (!listFilters.length) return null;
  return (
    <Box>
      <Typography sx={{ fontSize: '10px' }}>{t('label.split-tabs')}</Typography>
      <Select
        value={draft.splitByFilterId ?? ''}
        onChange={e => onUpdate({ splitByFilterId: e.target.value || null })}
        options={[
          { value: '', label: t('label.no-split') },
          ...listFilters.map(f => ({
            value: f.id,
            label: t('label.split-by', { name: f.name }),
          })),
        ]}
      />
    </Box>
  );
};
