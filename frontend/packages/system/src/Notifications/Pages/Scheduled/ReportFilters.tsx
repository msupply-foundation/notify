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
  return applicableFilters(
    filters ?? [],
    sql,
    draft.perRecipientFilterId ?? draft.splitByFilterId
  );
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

/** Each person sees only their own values of a list filter, e.g. their programmes */
export const WhoSeesWhatSelect = ({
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
  const perRecipient = listFilters.find(
    f => f.id === draft.perRecipientFilterId
  );
  return (
    <Box display="flex" flexDirection="column" gap={1}>
      <Typography sx={{ fontSize: '12px', fontWeight: 700 }}>
        {t('label.who-sees-what')}
      </Typography>
      <Select
        value={draft.perRecipientFilterId ?? ''}
        onChange={e =>
          onUpdate({
            perRecipientFilterId: e.target.value || null,
            splitByFilterId: null,
          })
        }
        options={[
          { value: '', label: t('label.everyone-sees-all') },
          ...listFilters.map(f => ({
            value: f.id,
            label: t('label.own-values-only', { name: f.name }),
          })),
        ]}
      />
      {perRecipient && (
        <Typography sx={{ fontSize: '12px' }}>
          {t('message.own-values-help', {
            name: perRecipient.name,
            key: perRecipient.key,
          })}
        </Typography>
      )}
    </Box>
  );
};
