import React, { useEffect, useState } from 'react';
import Chip from '@mui/material/Chip';
import ToggleButton from '@mui/material/ToggleButton';
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup';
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
import { parentsOf, usesKey } from './FilterPickers';

type FilterDraft = Omit<NotificationFilterRowFragment, '__typename'>;

const emptyFilter = (): FilterDraft => ({
  id: FnUtils.generateUUID(),
  name: '',
  key: '',
  filterType: FilterTypeNode.List,
  optionsQuery: '',
  multiSelect: true,
  includeAll: true,
});

const PREVIEW_LIMIT = 50;

const typeHelp = {
  [FilterTypeNode.List]: 'message.filter-type-list-help',
  [FilterTypeNode.Lookback]: 'message.filter-type-lookback-help',
  [FilterTypeNode.Text]: 'message.filter-type-text-help',
} as const;

/** A titled box in the filter editor */
const Section = ({
  title,
  children,
}: {
  title: string;
  children: React.ReactNode;
}) => (
  <Box
    padding={2}
    display="flex"
    flexDirection="column"
    gap={1.5}
    sx={{ border: 1, borderColor: 'divider', borderRadius: '12px' }}
  >
    <Typography sx={{ fontWeight: 700, fontSize: '15px' }}>{title}</Typography>
    {children}
  </Box>
);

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
              <TableCell>{t('label.uses-filters')}</TableCell>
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
                <TableCell>
                  {parentsOf(f, filters)
                    .map(p => p.name)
                    .join(', ')}
                </TableCell>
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
    isList && !!previewQuery.trim()
  );

  const update = (patch: Partial<FilterDraft>) =>
    setDraft(d => ({ ...d, ...patch }));
  // Other filters whose keys this options query uses; their picks narrow it
  const usedFilters = isList
    ? allFilters.filter(
        f => f.id !== draft.id && usesKey(draft.optionsQuery, f.key)
      )
    : [];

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
        <Section title={t('label.general')}>
          <Box display="flex" gap={2} flexWrap="wrap">
            <Box flex={1} minWidth={220}>
              <BasicTextInput
                fullWidth
                label={t('label.name')}
                value={draft.name}
                onChange={e => update({ name: e.target.value })}
                helperText={t('message.filter-name-help')}
                InputLabelProps={{ shrink: true }}
              />
            </Box>
            <Box flex={1} minWidth={220}>
              <BasicTextInput
                fullWidth
                label={t('label.filter-key')}
                value={draft.key}
                onChange={e =>
                  update({
                    key: e.target.value.toLowerCase().replace(/\s+/g, '_'),
                  })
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
            </Box>
          </Box>
          <Box>
            <Typography sx={{ fontSize: '12px', marginBottom: 0.5 }}>
              {t('label.filter-type')}
            </Typography>
            <ToggleButtonGroup
              exclusive
              size="small"
              value={draft.filterType}
              onChange={(_, v) => v && update({ filterType: v })}
            >
              {Object.values(FilterTypeNode).map(v => (
                <ToggleButton key={v} value={v} sx={{ paddingX: 2 }}>
                  {t(typeLabel[v])}
                </ToggleButton>
              ))}
            </ToggleButtonGroup>
            <Typography sx={{ fontSize: '12px', paddingTop: 0.5 }}>
              {t(typeHelp[draft.filterType])}
            </Typography>
          </Box>
        </Section>

        {isList && (
          <Section title={t('label.options')}>
            <BufferedTextArea
              value={draft.optionsQuery}
              onChange={e => update({ optionsQuery: e.target.value })}
              placeholder="SELECT id, name FROM store ORDER BY name"
              InputProps={{
                sx: {
                  backgroundColor: 'background.menu',
                  fontFamily: 'monospace',
                  fontSize: '13px',
                },
              }}
              minRows={4}
              maxRows={12}
            />
            <Typography sx={{ fontSize: '12px' }}>
              {t('message.options-columns-help')}
            </Typography>
            <Typography sx={{ fontSize: '12px' }}>
              {usedFilters.length > 0
                ? t('message.uses-filters', {
                    names: usedFilters.map(f => f.name).join(', '),
                  })
                : t('message.options-follow-help')}
            </Typography>
            <Box
              padding={1.5}
              sx={{ backgroundColor: 'background.menu', borderRadius: '8px' }}
            >
              <Box display="flex" alignItems="center" gap={1}>
                <Typography sx={{ fontSize: '13px', fontWeight: 700 }}>
                  {t('label.preview-of-values')}
                  {options.data && !options.isError
                    ? ` (${options.data.length})`
                    : ''}
                </Typography>
                <MuiIconButton
                  size="small"
                  title={t('button.run-query')}
                  disabled={!draft.optionsQuery.trim() || options.isFetching}
                  onClick={() =>
                    previewQuery === draft.optionsQuery
                      ? options.refetch()
                      : setPreviewQuery(draft.optionsQuery)
                  }
                >
                  <RunIcon fontSize="small" />
                </MuiIconButton>
              </Box>
              <Box paddingTop={1}>
                {!draft.optionsQuery.trim() ? (
                  <Typography sx={{ fontSize: '12px', fontStyle: 'italic' }}>
                    {t('message.preview-type-query')}
                  </Typography>
                ) : options.isError ? (
                  <Alert severity="error">
                    {(options.error as Error)?.message}
                  </Alert>
                ) : options.data && options.data.length === 0 ? (
                  <Typography sx={{ fontSize: '12px', fontStyle: 'italic' }}>
                    {t('message.no-options')}
                  </Typography>
                ) : (
                  <Box display="flex" flexWrap="wrap" gap={0.5}>
                    {(options.data ?? []).slice(0, PREVIEW_LIMIT).map(o => (
                      <Chip
                        key={o.value}
                        size="small"
                        label={o.label}
                        title={o.label === o.value ? undefined : o.value}
                        sx={{ backgroundColor: 'background.paper' }}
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
            </Box>
          </Section>
        )}

        {isList && (
          <Section title={t('label.selection')}>
            <Box display="flex" alignItems="flex-start" gap={1}>
              <Checkbox
                id="multiSelect"
                checked={draft.multiSelect}
                onClick={() => update({ multiSelect: !draft.multiSelect })}
              />
              <label htmlFor="multiSelect">
                <Typography>{t('label.multi-select')}</Typography>
              </label>
            </Box>
            <Box display="flex" alignItems="flex-start" gap={1}>
              <Checkbox
                id="includeAll"
                checked={draft.includeAll}
                onClick={() => update({ includeAll: !draft.includeAll })}
              />
              <label htmlFor="includeAll">
                <Typography>{t('label.include-all')}</Typography>
                <Typography sx={{ fontSize: '12px' }}>
                  {t('message.include-all-help')}
                </Typography>
              </label>
            </Box>
          </Section>
        )}

        {!isNew && (
          <Box display="flex" justifyContent="flex-start">
            <LoadingButton
              isLoading={deleting}
              onClick={del}
              startIcon={<DeleteIcon />}
              color="error"
              variant="outlined"
            >
              {t('button.delete-filter')}
            </LoadingButton>
          </Box>
        )}
      </Box>
    </Modal>
  );
};
