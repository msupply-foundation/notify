import React, { useEffect, useState } from 'react';
import Chip from '@mui/material/Chip';
import MuiIconButton from '@mui/material/IconButton';
import Alert from '@mui/material/Alert';
import Table from '@mui/material/Table';
import TableBody from '@mui/material/TableBody';
import TableCell from '@mui/material/TableCell';
import TableHead from '@mui/material/TableHead';
import TableRow from '@mui/material/TableRow';
import {
  AppBarButtonsPortal,
  BasicSpinner,
  BasicTextInput,
  Box,
  BufferedTextArea,
  Checkbox,
  DialogButton,
  FilterTypeNode,
  FnUtils,
  LoadingButton,
  PlusCircleIcon,
  RunIcon,
  Select,
  Typography,
  useDialog,
  useNotification,
  useTranslation,
} from '@notify-frontend/common';
import { ChevronDownIcon, DeleteIcon } from '@common/icons';
import {
  NotificationFilterRowFragment,
  useDeleteNotificationFilter,
  useNotificationFilterOptionsPreview,
  useNotificationFilters,
  useReorderNotificationFilters,
  useUpsertNotificationFilter,
} from '../api';

type FilterDraft = Omit<NotificationFilterRowFragment, '__typename'>;

const emptyFilter = (): FilterDraft => ({
  id: FnUtils.generateUUID(),
  name: '',
  key: '',
  filterType: FilterTypeNode.List,
  optionsQuery: '',
  multiSelect: true,
  parentFilterId: null,
  includeAll: true,
});

const PREVIEW_LIMIT = 50;

const typeLabel = {
  [FilterTypeNode.List]: 'label.filter-type-list',
  [FilterTypeNode.Lookback]: 'label.filter-type-lookback',
  [FilterTypeNode.Text]: 'label.filter-type-text',
} as const;

/** Report filters: set up once, used by queries by their key */
export const FiltersPage = () => {
  const t = useTranslation('system');
  const { data: filters, isLoading } = useNotificationFilters();
  const [editing, setEditing] = useState<FilterDraft | null>(null);
  const nameOf = (id?: string | null) =>
    filters?.find(f => f.id === id)?.name ?? '';
  const { mutateAsync: reorder } = useReorderNotificationFilters();
  const { error } = useNotification();

  // Swap with the neighbour above (-1) or below (+1)
  const move = (index: number, step: -1 | 1) => {
    if (!filters) return;
    const ids = filters.map(f => f.id);
    const other = index + step;
    if (other < 0 || other >= ids.length) return;
    [ids[index], ids[other]] = [ids[other] as string, ids[index] as string];
    reorder({ ids }).catch(e => error((e as Error).message)());
  };

  return (
    <Box padding={2} display="flex" flexDirection="column" gap={2}>
      <AppBarButtonsPortal>
        <LoadingButton
          isLoading={false}
          startIcon={<PlusCircleIcon />}
          onClick={() => setEditing(emptyFilter())}
        >
          {t('label.new-filter')}
        </LoadingButton>
      </AppBarButtonsPortal>
      <Typography>{t('message.filters-intro')}</Typography>
      {isLoading ? (
        <BasicSpinner />
      ) : !filters?.length ? (
        <Typography sx={{ fontStyle: 'italic' }}>
          {t('message.no-filters')}
        </Typography>
      ) : (
        <Table size="small">
          <TableHead>
            <TableRow>
              <TableCell sx={{ width: 90 }}>{t('label.order')}</TableCell>
              <TableCell>{t('label.name')}</TableCell>
              <TableCell>{t('label.filter-key')}</TableCell>
              <TableCell>{t('label.filter-type')}</TableCell>
              <TableCell>{t('label.narrowed-by')}</TableCell>
            </TableRow>
          </TableHead>
          <TableBody>
            {filters.map((f, i) => (
              <TableRow
                key={f.id}
                hover
                sx={{ cursor: 'pointer' }}
                onClick={() => setEditing(f)}
              >
                <TableCell onClick={e => e.stopPropagation()}>
                  <MuiIconButton
                    size="small"
                    disabled={i === 0}
                    title={t('label.move-up')}
                    onClick={() => move(i, -1)}
                  >
                    <ChevronDownIcon
                      fontSize="small"
                      sx={{ transform: 'rotate(180deg)' }}
                    />
                  </MuiIconButton>
                  <MuiIconButton
                    size="small"
                    disabled={i === filters.length - 1}
                    title={t('label.move-down')}
                    onClick={() => move(i, 1)}
                  >
                    <ChevronDownIcon fontSize="small" />
                  </MuiIconButton>
                </TableCell>
                <TableCell>{f.name}</TableCell>
                <TableCell>
                  <code>{`{{ ${f.key}${
                    f.filterType === FilterTypeNode.Lookback ? '_from' : ''
                  } }}`}</code>
                </TableCell>
                <TableCell>{t(typeLabel[f.filterType])}</TableCell>
                <TableCell>{nameOf(f.parentFilterId)}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      )}
      {editing && (
        <FilterEditModal
          filter={editing}
          allFilters={filters ?? []}
          isNew={!filters?.some(f => f.id === editing.id)}
          onClose={() => setEditing(null)}
        />
      )}
    </Box>
  );
};

const FilterEditModal = ({
  filter,
  allFilters,
  isNew,
  onClose,
}: {
  filter: FilterDraft;
  allFilters: NotificationFilterRowFragment[];
  isNew: boolean;
  onClose: () => void;
}) => {
  const t = useTranslation('system');
  const { Modal } = useDialog({ isOpen: true, onClose });
  const { success, error } = useNotification();
  const [draft, setDraft] = useState<FilterDraft>(filter);
  const { mutateAsync: upsert, isLoading: saving } =
    useUpsertNotificationFilter();
  const { mutateAsync: remove, isLoading: deleting } =
    useDeleteNotificationFilter();
  const isList = draft.filterType === FilterTypeNode.List;

  // Preview what's in the box (saved or not), shortly after typing stops
  const [previewQuery, setPreviewQuery] = useState(draft.optionsQuery);
  useEffect(() => {
    const timer = setTimeout(() => setPreviewQuery(draft.optionsQuery), 800);
    return () => clearTimeout(timer);
  }, [draft.optionsQuery]);
  const options = useNotificationFilterOptionsPreview(
    previewQuery,
    draft.parentFilterId,
    isList && !!previewQuery.trim()
  );

  const update = (patch: Partial<FilterDraft>) =>
    setDraft(d => ({ ...d, ...patch }));
  const parents = allFilters.filter(
    f => f.id !== draft.id && f.filterType === FilterTypeNode.List
  );

  const save = async () => {
    try {
      await upsert({
        input: {
          id: draft.id,
          name: draft.name,
          key: draft.key,
          filterType: draft.filterType,
          optionsQuery: isList ? draft.optionsQuery : '',
          multiSelect: draft.multiSelect,
          parentFilterId: isList ? draft.parentFilterId : null,
          includeAll: draft.includeAll,
        },
      });
      success(t('message.filter-saved'))();
      onClose();
    } catch (e) {
      error((e as Error).message)();
    }
  };

  const del = async () => {
    try {
      await remove({ id: draft.id });
      onClose();
    } catch (e) {
      error((e as Error).message)();
    }
  };

  return (
    <Modal
      title={isNew ? t('label.new-filter') : t('label.edit-filter')}
      width={Math.min(window.innerWidth - 100, 800)}
      height={Math.min(window.innerHeight - 100, 720)}
      slideAnimation={false}
      cancelButton={<DialogButton variant="cancel" onClick={onClose} />}
      okButton={
        <LoadingButton
          isLoading={saving}
          onClick={save}
          disabled={!draft.name || !draft.key}
        >
          {t('button.save')}
        </LoadingButton>
      }
    >
      <Box display="flex" flexDirection="column" gap={2}>
        <BasicTextInput
          label={t('label.name')}
          value={draft.name}
          onChange={e => update({ name: e.target.value })}
          helperText={t('message.filter-name-help')}
          InputLabelProps={{ shrink: true }}
        />
        <BasicTextInput
          label={t('label.filter-key')}
          value={draft.key}
          onChange={e =>
            update({ key: e.target.value.toLowerCase().replace(/\s+/g, '_') })
          }
          helperText={t('message.filter-key-help', {
            example:
              draft.filterType === FilterTypeNode.Lookback
                ? `{{ ${draft.key || 'period'}_from }} / {{ ${
                    draft.key || 'period'
                  }_to }}`
                : `{{ ${draft.key || 'store_ids'} }}`,
          })}
          InputLabelProps={{ shrink: true }}
        />
        <Box>
          <Typography sx={{ fontSize: '12px' }}>
            {t('label.filter-type')}
          </Typography>
          <Select
            value={draft.filterType}
            onChange={e =>
              update({ filterType: e.target.value as FilterTypeNode })
            }
            options={Object.values(FilterTypeNode).map(v => ({
              value: v,
              label: t(typeLabel[v]),
            }))}
          />
        </Box>
        {isList && (
          <>
            <BufferedTextArea
              label={t('label.options-query')}
              value={draft.optionsQuery}
              onChange={e => update({ optionsQuery: e.target.value })}
              helperText={t('message.options-query-help')}
              InputLabelProps={{ shrink: true }}
              minRows={3}
              maxRows={10}
            />
            <Box display="flex" alignItems="center" gap={1}>
              <Checkbox
                id="multiSelect"
                checked={draft.multiSelect}
                onClick={() => update({ multiSelect: !draft.multiSelect })}
              />
              <label htmlFor="multiSelect">{t('label.multi-select')}</label>
            </Box>
            <Box display="flex" alignItems="center" gap={1}>
              <Checkbox
                id="includeAll"
                checked={draft.includeAll}
                onClick={() => update({ includeAll: !draft.includeAll })}
              />
              <label htmlFor="includeAll">{t('label.include-all')}</label>
            </Box>
            <Box>
              <Typography sx={{ fontSize: '12px' }}>
                {t('label.narrowed-by')}
              </Typography>
              <Select
                value={draft.parentFilterId ?? ''}
                onChange={e =>
                  update({ parentFilterId: e.target.value || null })
                }
                options={[
                  { value: '', label: t('label.none') },
                  ...parents.map(p => ({ value: p.id, label: p.name })),
                ]}
              />
              {draft.parentFilterId && (
                <Typography sx={{ fontSize: '12px', paddingTop: 0.5 }}>
                  {t('message.narrowed-by-help', {
                    example: `{{ ${
                      allFilters.find(f => f.id === draft.parentFilterId)
                        ?.key ?? ''
                    } }}`,
                  })}
                </Typography>
              )}
            </Box>
            <Box display="flex" flexDirection="column" gap={1}>
              <Box display="flex" alignItems="center" gap={1}>
                <Typography sx={{ fontSize: '12px', fontWeight: 700 }}>
                  {t('label.preview-of-values')}
                  {options.data && !options.isError
                    ? ` (${options.data.length})`
                    : ''}
                </Typography>
                <LoadingButton
                  isLoading={options.isFetching}
                  disabled={!draft.optionsQuery.trim()}
                  startIcon={<RunIcon />}
                  variant="outlined"
                  onClick={() =>
                    previewQuery === draft.optionsQuery
                      ? options.refetch()
                      : setPreviewQuery(draft.optionsQuery)
                  }
                >
                  {t('button.run-query')}
                </LoadingButton>
              </Box>
              {options.isError ? (
                <Alert severity="error">
                  {(options.error as Error)?.message}
                </Alert>
              ) : options.data && options.data.length === 0 ? (
                <Typography sx={{ fontSize: '12px', fontStyle: 'italic' }}>
                  {t('message.no-options')}
                </Typography>
              ) : (
                <Box display="flex" flexWrap="wrap" gap={0.5}>
                  {draft.includeAll && options.data && (
                    <Chip size="small" color="primary" label={t('label.all')} />
                  )}
                  {(options.data ?? []).slice(0, PREVIEW_LIMIT).map(o => (
                    <Chip
                      key={o.value}
                      size="small"
                      label={o.label}
                      title={o.label === o.value ? undefined : o.value}
                    />
                  ))}
                  {(options.data?.length ?? 0) > PREVIEW_LIMIT && (
                    <Chip
                      size="small"
                      variant="outlined"
                      label={t('label.and-more', {
                        count: (options.data?.length ?? 0) - PREVIEW_LIMIT,
                      })}
                    />
                  )}
                </Box>
              )}
            </Box>
          </>
        )}
        {!isNew && (
          <Box>
            <LoadingButton
              isLoading={deleting}
              onClick={del}
              startIcon={<DeleteIcon />}
              color="error"
            >
              {t('button.delete-filter')}
            </LoadingButton>
          </Box>
        )}
      </Box>
    </Modal>
  );
};
