import React, { FC, useState } from 'react';
import Alert from '@mui/material/Alert';
import AlertTitle from '@mui/material/AlertTitle';
import Table from '@mui/material/Table';
import TableBody from '@mui/material/TableBody';
import TableCell from '@mui/material/TableCell';
import TableHead from '@mui/material/TableHead';
import TableRow from '@mui/material/TableRow';
import Tab from '@mui/material/Tab';
import Tabs from '@mui/material/Tabs';
import { useDialog } from '@common/hooks';
import { useTranslation } from '@common/intl';
import {
  BasicSpinner,
  Box,
  DialogButton,
  LoadingButton,
  Select,
  Typography,
} from '@notify-frontend/common';
import { DownloadIcon } from '@common/icons';
import { PreviewScheduledNotificationQuery } from '../../api/operations.generated';

export type ScheduledPreview =
  PreviewScheduledNotificationQuery['previewScheduledNotification'];

interface PreviewModalProps {
  isOpen: boolean;
  onClose: () => void;
  isLoading: boolean;
  preview: ScheduledPreview | null;
  onSendTest: () => void;
  isSendingTest: boolean;
}

const XLSX_TYPE =
  'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet';

const download = (fileName: string, base64: string) => {
  const bytes = Uint8Array.from(atob(base64), c => c.charCodeAt(0));
  const url = URL.createObjectURL(new Blob([bytes], { type: XLSX_TYPE }));
  const link = document.createElement('a');
  link.href = url;
  link.download = fileName;
  link.click();
  URL.revokeObjectURL(url);
};

// Rows come as a JSON array of objects, in the query's column order
const parseRows = (rows: string): Record<string, unknown>[] => {
  try {
    const parsed = JSON.parse(rows);
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
};

const cellText = (value: unknown) =>
  value === null || value === undefined
    ? ''
    : typeof value === 'object'
    ? JSON.stringify(value)
    : String(value);

export const PreviewModal: FC<PreviewModalProps> = ({
  isOpen,
  onClose,
  isLoading,
  preview,
  onSendTest,
  isSendingTest,
}) => {
  const t = useTranslation('system');
  const { Modal } = useDialog({ isOpen, onClose });
  const [tab, setTab] = useState<'email' | 'data'>('email');
  const [tableIndex, setTableIndex] = useState(0);

  const tables = preview?.tables ?? [];
  const table = tables[Math.min(tableIndex, Math.max(tables.length - 1, 0))];
  const rows = table ? parseRows(table.rows) : [];
  const columns = rows[0] ? Object.keys(rows[0]) : [];

  return (
    <Modal
      height={Math.min(window.innerHeight - 100, 760)}
      width={Math.min(window.innerWidth - 100, 1000)}
      title={t('label.preview')}
      slideAnimation={false}
      cancelButton={<DialogButton variant="cancel" onClick={onClose} />}
      okButton={
        <LoadingButton
          onClick={onSendTest}
          isLoading={isSendingTest}
          disabled={isLoading || !!preview?.error}
        >
          {t('button.send-test-to-me')}
        </LoadingButton>
      }
    >
      {isLoading || !preview ? (
        <BasicSpinner />
      ) : (
        <Box display="flex" flexDirection="column" gap={2}>
          {preview.error && (
            <Alert severity="error">
              <AlertTitle>{t('message.preview-would-not-send')}</AlertTitle>
              {preview.error}
            </Alert>
          )}
          <Tabs value={tab} onChange={(_, value) => setTab(value)}>
            <Tab value="email" label={t('label.email')} />
            <Tab value="data" label={t('label.data')} />
          </Tabs>

          {tab === 'email' && (
            <Box display="flex" flexDirection="column" gap={2}>
              {preview.messages.length === 0 && !preview.error && (
                <Typography>{t('message.preview-nothing-to-send')}</Typography>
              )}
              {preview.messages.map((message, i) => (
                <Box
                  key={i}
                  sx={{ border: 1, borderColor: 'divider', borderRadius: 2 }}
                  padding={2}
                >
                  <Typography sx={{ fontSize: '12px' }}>
                    {t('label.to')}:{' '}
                    {message.recipients.length
                      ? message.recipients
                          .map(r => `${r.name} <${r.toAddress}>`)
                          .join(', ')
                      : t('message.preview-no-recipients')}
                  </Typography>
                  <Typography sx={{ fontWeight: 700, paddingTop: 1 }}>
                    {message.subject}
                  </Typography>
                  <Typography
                    component="pre"
                    sx={{
                      whiteSpace: 'pre-wrap',
                      fontFamily: 'inherit',
                      paddingTop: 1,
                    }}
                  >
                    {message.body}
                  </Typography>
                </Box>
              ))}
              {preview.attachmentFileName && preview.attachmentBase64 && (
                <Box display="flex" alignItems="center" gap={2}>
                  <Typography>
                    {t('label.attachment')}:{' '}
                    <strong>{preview.attachmentFileName}</strong>
                  </Typography>
                  <LoadingButton
                    isLoading={false}
                    startIcon={<DownloadIcon />}
                    onClick={() =>
                      download(
                        preview.attachmentFileName ?? 'report.xlsx',
                        preview.attachmentBase64 ?? ''
                      )
                    }
                  >
                    {t('button.download')}
                  </LoadingButton>
                </Box>
              )}
            </Box>
          )}

          {tab === 'data' && (
            <Box display="flex" flexDirection="column" gap={1}>
              {tables.length === 0 ? (
                <Typography>{t('message.preview-no-data')}</Typography>
              ) : (
                <>
                  {tables.length > 1 && (
                    <Select
                      value={String(tableIndex)}
                      onChange={e => setTableIndex(Number(e.target.value))}
                      options={tables.map((tb, i) => ({
                        label: tb.name,
                        value: String(i),
                      }))}
                    />
                  )}
                  <Typography sx={{ fontSize: '12px' }}>
                    {table?.title} ·{' '}
                    {t('label.row-count', { count: rows.length })}
                    {table?.filters.length
                      ? ` · ${table.filters.join(' · ')}`
                      : ''}
                  </Typography>
                  {rows.length === 0 ? (
                    <Typography sx={{ fontStyle: 'italic' }}>
                      {t('message.preview-no-rows')}
                    </Typography>
                  ) : (
                    <Box sx={{ overflow: 'auto', maxHeight: 420 }}>
                      <Table size="small" stickyHeader>
                        <TableHead>
                          <TableRow>
                            {columns.map(c => (
                              <TableCell key={c} sx={{ fontWeight: 700 }}>
                                {c}
                              </TableCell>
                            ))}
                          </TableRow>
                        </TableHead>
                        <TableBody>
                          {rows.map((row, i) => (
                            <TableRow key={i}>
                              {columns.map(c => (
                                <TableCell key={c}>
                                  {cellText(row[c])}
                                </TableCell>
                              ))}
                            </TableRow>
                          ))}
                        </TableBody>
                      </Table>
                    </Box>
                  )}
                </>
              )}
            </Box>
          )}
        </Box>
      )}
    </Modal>
  );
};
