import React, { useEffect } from 'react';
import { useTranslation } from '@common/intl';
import {
  AppBarButtonsPortal,
  AppBarContentPortal,
  DataTable,
  LoadingButton,
  NothingHere,
  PlusCircleIcon,
  SearchAndDeleteToolbar,
  TableProvider,
  Tooltip,
  Typography,
  createTableStore,
  useColumns,
} from '@common/ui';
import { useEditModal, useQueryParamsState } from '@common/hooks';
import Alert from '@mui/material/Alert';
import AlertTitle from '@mui/material/AlertTitle';
import { NotificationConfigRowFragment, useNotificationConfigs } from '../api';
import { useDeleteNotificationConfig } from '../api/hooks/useDeleteNotificationConfig';
import { ConfigKind, ConfigStatus, useNavigate } from '@notify-frontend/common';
import { configRoute } from '../navigate';
import { CreateNotificationModal } from '../Pages/CreateNotificationModal';

type ListViewProps = {
  kind: ConfigKind | null;
};

export const ListView = ({ kind }: ListViewProps) => {
  const t = useTranslation('system');
  const navigate = useNavigate();

  const {
    filter,
    queryParams,
    updatePaginationQuery,
    updateSortQuery,
    updateFilterQuery,
  } = useQueryParamsState();

  useEffect(() => {
    if (kind !== null) {
      updateFilterQuery({ kind: { equalTo: kind } });
    } else {
      filter.onClearFilterRule('kind');
    }
  }, [kind]);

  const columns = useColumns<NotificationConfigRowFragment>(
    [
      { key: 'title', label: 'label.title' },
      {
        key: 'kind',
        label: 'label.kind',
        sortable: true,
        Cell: props => (
          <Typography>{t(`config-kind.${props.rowData.kind}`)}</Typography>
        ),
      },
      {
        key: 'status',
        label: 'label.status',
        sortable: true,
        Cell: props => (
          <Typography>{t(`config-status.${props.rowData.status}`)}</Typography>
        ),
      },
      {
        key: 'lastFailure',
        label: 'label.last-run',
        sortable: false,
        Cell: props =>
          props.rowData.lastFailure ? (
            <Tooltip title={props.rowData.lastFailure.reason}>
              <Typography sx={{ color: 'error.main', fontWeight: 700 }}>
                {t('label.last-run-failed')}
              </Typography>
            </Tooltip>
          ) : null,
      },
      {
        key: 'nextDueDatetime',
        label: 'label.next-send',
        sortable: false,
        Cell: props => <Typography>{formatNextSend(props.rowData)}</Typography>,
      },
      'selection',
    ],
    { sortBy: queryParams.sortBy, onChangeSortBy: updateSortQuery },
    [queryParams.sortBy, updateSortQuery]
  );

  const { data, isError, isLoading } = useNotificationConfigs(queryParams);
  const notificationConfigs = data?.nodes ?? [];

  // Reports whose last run failed in the past day
  const dayAgo = Date.now() - 24 * 60 * 60 * 1000;
  const recentFailures = notificationConfigs.filter(
    n => n.lastFailure && new Date(n.lastFailure.failedAt).getTime() > dayAgo
  );

  const { mutateAsync: deleteNotificationConfig, invalidateQueries } =
    useDeleteNotificationConfig();

  const onClick = (entity: NotificationConfigRowFragment) => {
    navigate(configRoute(entity.kind, entity.id));
  };

  const { isOpen, onClose, onOpen } =
    useEditModal<NotificationConfigRowFragment>();

  const pagination = {
    page: queryParams.page,
    offset: queryParams.offset,
    first: queryParams.first,
    total: data?.totalCount,
  };

  return (
    <>
      <CreateNotificationModal
        isOpen={isOpen}
        onClose={() => {
          onClose();
        }}
      />
      <AppBarButtonsPortal>
        <LoadingButton
          isLoading={false}
          startIcon={<PlusCircleIcon />}
          onClick={() => onOpen()}
        >
          {t('label.new-notification')}
        </LoadingButton>
      </AppBarButtonsPortal>
      {recentFailures.length > 0 && (
        <Alert severity="error" sx={{ margin: 2, marginBottom: 0 }}>
          <AlertTitle>
            {t('message.reports-failed', { count: recentFailures.length })}
          </AlertTitle>
          {recentFailures.map(n => n.title).join(', ')}.{' '}
          {t('message.reports-failed-detail')}
        </Alert>
      )}
      <TableProvider createStore={createTableStore}>
        <AppBarContentPortal sx={{ paddingBottom: '16px', flex: 1 }}>
          <SearchAndDeleteToolbar
            data={notificationConfigs}
            filter={filter}
            deleteItem={deleteNotificationConfig}
            invalidateQueries={invalidateQueries}
          />
        </AppBarContentPortal>
        <DataTable
          columns={columns}
          data={notificationConfigs}
          isError={isError}
          isLoading={isLoading}
          onRowClick={onClick}
          noDataElement={<NothingHere body={t('messages.no-notifications')} />}
          pagination={pagination}
          onChangePage={updatePaginationQuery}
        />
      </TableProvider>
    </>
  );
};

// Only scheduled notifications that are switched on have a next send
const formatNextSend = (row: NotificationConfigRowFragment): string => {
  if (row.kind !== ConfigKind.Scheduled || row.status !== ConfigStatus.Enabled)
    return '—';
  if (!row.nextDueDatetime) return '—';
  return new Date(row.nextDueDatetime).toLocaleString(undefined, {
    weekday: 'short',
    day: 'numeric',
    month: 'short',
    hour: '2-digit',
    minute: '2-digit',
  });
};
