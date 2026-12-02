import React from 'react';
import {
  Box,
  FilterTypeNode,
  Select,
  Typography,
  useTranslation,
} from '@notify-frontend/common';
import {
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

interface ReportFiltersProps {
  draft: ScheduledNotification;
  onUpdate: (patch: Partial<ScheduledNotification>) => void;
  queries: NotificationQueryRowFragment[];
}

/** The filters a report's queries use, and an Excel split choice */
export const ReportFilters = ({
  draft,
  onUpdate,
  queries,
}: ReportFiltersProps) => {
  const t = useTranslation('system');
  const { data: filters } = useNotificationFilters();
  const { data: sqlRecipientLists } = useSqlRecipientLists({ first: 1000 });
  // Recipient lists can use filters too
  const queriesSql = queries
    .filter(q => draft.notificationQueryIds.includes(q.id))
    .map(q => q.query)
    .concat(
      (sqlRecipientLists?.nodes ?? [])
        .filter(l => draft.sqlRecipientListIds.includes(l.id))
        .map(l => l.query)
    );
  const used = applicableFilters(
    filters ?? [],
    queriesSql,
    draft.perRecipientFilterId ?? draft.splitByFilterId
  );
  if (!used.length) return null;

  const listFilters = used.filter(f => f.filterType === FilterTypeNode.List);
  const perRecipient = listFilters.find(
    f => f.id === draft.perRecipientFilterId
  );

  return (
    <Box display="flex" flexDirection="column" gap={2}>
      <Typography sx={{ fontSize: '12px' }}>
        {t('message.report-filters-help')}
      </Typography>
      <FilterPickers
        used={used}
        selections={draft.filterSelections}
        onChange={filterSelections => onUpdate({ filterSelections })}
      />
      {listFilters.length > 0 && (
        <Box>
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
            <Typography sx={{ fontSize: '12px', paddingTop: 1 }}>
              {t('message.own-values-help', {
                name: perRecipient.name,
                key: perRecipient.key,
              })}
            </Typography>
          )}
        </Box>
      )}
      {draft.output === 'excel' && !perRecipient && listFilters.length > 0 && (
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
