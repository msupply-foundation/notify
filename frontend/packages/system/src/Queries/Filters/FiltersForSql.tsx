import React, { useState } from 'react';
import Chip from '@mui/material/Chip';
import {
  Box,
  FilterTypeNode,
  TeraUtils,
  Typography,
  useTranslation,
} from '@notify-frontend/common';
import {
  useNotificationFilterTestValues,
  useNotificationFilters,
} from '../api';
import {
  applicableFilters,
  FilterPick,
  FilterPickers,
  filterProvidedNames,
  usesKey,
} from './FilterPickers';

/** The filters some SQL uses, typed parameters left over, and test values */
export const useFiltersForSql = (sql: string) => {
  const { data: filters } = useNotificationFilters();
  const provided = filterProvidedNames(filters ?? []);
  const used = applicableFilters(filters ?? [], [sql], null);
  const [selections, setSelections] = useState<Record<string, FilterPick>>({});
  const { mutateAsync: testValues } = useNotificationFilterTestValues();

  // Typed parameters are only the names no filter fills in
  const typedParams = TeraUtils.extractParams(sql).filter(
    p => !provided.has(p)
  );

  /** Adds the filters' values (for the current picks) to typed params JSON */
  const withFilterValues = async (paramsJson: string): Promise<string> => {
    if (!used.length) return paramsJson;
    const result = await testValues({
      sql,
      selections: Object.entries(selections).map(([filterId, s]) => ({
        filterId,
        ...s,
      })),
    });
    const typed = JSON.parse(paramsJson || '{}');
    const fromFilters = JSON.parse(result.notificationFilterTestValues || '{}');
    return JSON.stringify({ ...typed, ...fromFilters });
  };

  return {
    filters: filters ?? [],
    provided,
    used,
    typedParams,
    selections,
    setSelections,
    withFilterValues,
  };
};

/** How to use a filter's key in SQL */
export const keySnippet = (key: string, type: FilterTypeNode) =>
  type === FilterTypeNode.Lookback
    ? `BETWEEN {{ ${key}_from }} AND {{ ${key}_to }}`
    : type === FilterTypeNode.Text
    ? `= {{ ${key} }}`
    : `IN ({{ ${key} }})`;

/**
 * Every filter as a chip: ticked if the SQL uses it, click to add its key.
 * Then dropdowns for the used ones, to test with real values.
 */
export const FiltersForSql = ({
  sql,
  onInsert,
  state,
}: {
  sql: string;
  /** Adds a snippet to the SQL; omit to hide the chips */
  onInsert?: (snippet: string) => void;
  state: ReturnType<typeof useFiltersForSql>;
}) => {
  const t = useTranslation('system');
  const { filters, used, selections, setSelections } = state;
  if (!filters.length) return null;

  return (
    <Box display="flex" flexDirection="column" gap={1} paddingTop={1}>
      {onInsert && (
        <>
          <Typography sx={{ fontSize: '12px', fontWeight: 700 }}>
            {t('label.report-filters')}
          </Typography>
          <Box display="flex" flexWrap="wrap" gap={1}>
            {filters.map(f => {
              const isUsed = usesKey(sql, f.key);
              return (
                <Chip
                  key={f.id}
                  label={`${isUsed ? '✓ ' : '+ '}${f.name}`}
                  color={isUsed ? 'primary' : 'default'}
                  variant={isUsed ? 'filled' : 'outlined'}
                  onClick={
                    isUsed
                      ? undefined
                      : () => onInsert(keySnippet(f.key, f.filterType))
                  }
                  title={
                    isUsed
                      ? t('message.filter-used')
                      : t('message.filter-add', {
                          snippet: keySnippet(f.key, f.filterType),
                        })
                  }
                />
              );
            })}
          </Box>
        </>
      )}
      {used.length > 0 && (
        <>
          <Typography sx={{ fontSize: '12px' }}>
            {t('message.filter-test-values')}
          </Typography>
          <FilterPickers
            used={used}
            selections={selections}
            onChange={setSelections}
          />
        </>
      )}
    </Box>
  );
};
