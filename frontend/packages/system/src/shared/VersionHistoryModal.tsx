import React, { useEffect, useState } from 'react';
import Alert from '@mui/material/Alert';
import Table from '@mui/material/Table';
import TableBody from '@mui/material/TableBody';
import TableCell from '@mui/material/TableCell';
import TableHead from '@mui/material/TableHead';
import TableRow from '@mui/material/TableRow';
import {
  BasicSpinner,
  Box,
  DialogButton,
  LoadingButton,
  Typography,
  useDialog,
  useTranslation,
} from '@notify-frontend/common';

export type Version = {
  id: string;
  version: number;
  createdAt: string;
  note: string;
  data: string;
  userName?: string | null;
};

/** Every value in a saved copy, by a readable path, e.g. "Body template" */
export const flatten = (
  value: unknown,
  path: string[] = [],
  out: Record<string, string> = {}
): Record<string, string> => {
  if (value && typeof value === 'object' && !Array.isArray(value)) {
    Object.entries(value as Record<string, unknown>).forEach(([k, v]) =>
      flatten(v, [...path, k], out)
    );
  } else {
    const key = path
      // The setup is stored under configuration_data; it's noise to people
      .filter(p => p !== 'configuration_data')
      .map(humanise)
      .join(' › ');
    out[key] =
      value === null || value === undefined
        ? ''
        : typeof value === 'string'
        ? value
        : Array.isArray(value) && value.every(v => typeof v !== 'object')
        ? value.join(', ')
        : JSON.stringify(value, null, 2);
  }
  return out;
};

const humanise = (key: string) => {
  const words = key
    .replace(/_/g, ' ')
    .replace(/([a-z])([A-Z])/g, '$1 $2')
    .toLowerCase();
  return words.charAt(0).toUpperCase() + words.slice(1);
};

/** Fields that differ between two saved copies */
export const changes = (from: string, to: string) => {
  const parse = (s: string) => {
    try {
      return flatten(JSON.parse(s));
    } catch {
      return {};
    }
  };
  const a = parse(from);
  const b = parse(to);
  return Array.from(new Set([...Object.keys(a), ...Object.keys(b)]))
    .filter(k => (a[k] ?? '') !== (b[k] ?? ''))
    .map(field => ({ field, before: a[field] ?? '', after: b[field] ?? '' }));
};

/** Saved versions, what each changed compared with now, and restore */
export const VersionHistoryModal = ({
  onClose,
  versions,
  isLoading,
  onRestore,
  isRestoring,
}: {
  onClose: () => void;
  versions: Version[] | undefined;
  isLoading: boolean;
  onRestore: (versionId: string) => Promise<void>;
  isRestoring: boolean;
}) => {
  const t = useTranslation('system');
  const { Modal } = useDialog({ isOpen: true, onClose });
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);
  const current = versions?.[0];
  const selected =
    versions?.find(v => v.id === selectedId) ?? versions?.[1] ?? current;

  useEffect(() => setConfirming(false), [selectedId]);

  const diff = selected && current ? changes(selected.data, current.data) : [];
  const isCurrent = !!selected && selected.id === current?.id;

  return (
    <Modal
      title={t('label.version-history')}
      width={Math.min(window.innerWidth - 100, 1100)}
      height={Math.min(window.innerHeight - 100, 760)}
      slideAnimation={false}
      cancelButton={<DialogButton variant="cancel" onClick={onClose} />}
      okButton={
        confirming ? (
          <LoadingButton
            isLoading={isRestoring}
            color="error"
            onClick={() =>
              selected && onRestore(selected.id).then(() => onClose())
            }
          >
            {t('button.confirm-restore', { version: selected?.version })}
          </LoadingButton>
        ) : (
          <LoadingButton
            isLoading={false}
            disabled={!selected || isCurrent}
            onClick={() => setConfirming(true)}
          >
            {t('button.restore-version', { version: selected?.version ?? '' })}
          </LoadingButton>
        )
      }
    >
      {isLoading ? (
        <BasicSpinner />
      ) : !versions?.length ? (
        <Typography>{t('message.no-versions')}</Typography>
      ) : (
        <Box display="flex" gap={2} height="100%">
          <Box
            sx={{
              width: 260,
              flexShrink: 0,
              overflowY: 'auto',
              borderRight: 1,
              borderColor: 'divider',
              paddingRight: 1,
            }}
          >
            {versions.map(v => (
              <Box
                key={v.id}
                onClick={() => setSelectedId(v.id)}
                sx={{
                  padding: 1.5,
                  marginBottom: 0.5,
                  borderRadius: '8px',
                  cursor: 'pointer',
                  backgroundColor:
                    v.id === selected?.id ? 'background.menu' : undefined,
                  '&:hover': { backgroundColor: 'background.menu' },
                }}
              >
                <Typography sx={{ fontWeight: 700, fontSize: '14px' }}>
                  {t('label.version-n', { version: v.version })}
                  {v.id === current?.id ? ` · ${t('label.current')}` : ''}
                </Typography>
                <Typography sx={{ fontSize: '12px' }}>
                  {new Date(v.createdAt).toLocaleString()}
                  {v.userName ? ` · ${v.userName}` : ''}
                </Typography>
                {v.note && (
                  <Typography sx={{ fontSize: '12px', fontStyle: 'italic' }}>
                    {v.note}
                  </Typography>
                )}
              </Box>
            ))}
          </Box>
          <Box flex={1} sx={{ overflowY: 'auto' }}>
            {confirming && (
              <Alert severity="warning" sx={{ marginBottom: 2 }}>
                {t('message.restore-warning', { version: selected?.version })}
              </Alert>
            )}
            {isCurrent ? (
              <Typography>{t('message.version-is-current')}</Typography>
            ) : (
              <>
                <Typography sx={{ fontWeight: 700, marginBottom: 1 }}>
                  {t('message.version-changes', {
                    version: selected?.version,
                    current: current?.version,
                  })}
                </Typography>
                {diff.length === 0 ? (
                  <Typography>{t('message.version-no-changes')}</Typography>
                ) : (
                  <Table size="small">
                    <TableHead>
                      <TableRow>
                        <TableCell sx={{ fontWeight: 700, width: '20%' }}>
                          {t('label.field')}
                        </TableCell>
                        <TableCell sx={{ fontWeight: 700 }}>
                          {t('label.version-n', { version: selected?.version })}
                        </TableCell>
                        <TableCell sx={{ fontWeight: 700 }}>
                          {t('label.now')}
                        </TableCell>
                      </TableRow>
                    </TableHead>
                    <TableBody>
                      {diff.map(d => (
                        <TableRow key={d.field} sx={{ verticalAlign: 'top' }}>
                          <TableCell>{d.field}</TableCell>
                          <TableCell
                            sx={{
                              whiteSpace: 'pre-wrap',
                              fontFamily: 'monospace',
                              fontSize: '12px',
                              backgroundColor: 'rgba(220, 0, 0, 0.06)',
                            }}
                          >
                            {d.before}
                          </TableCell>
                          <TableCell
                            sx={{
                              whiteSpace: 'pre-wrap',
                              fontFamily: 'monospace',
                              fontSize: '12px',
                              backgroundColor: 'rgba(0, 160, 0, 0.06)',
                            }}
                          >
                            {d.after}
                          </TableCell>
                        </TableRow>
                      ))}
                    </TableBody>
                  </Table>
                )}
              </>
            )}
          </Box>
        </Box>
      )}
    </Modal>
  );
};
