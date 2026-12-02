import React from 'react';
import Chip from '@mui/material/Chip';
import {
  Box,
  LoadingButton,
  PlusCircleIcon,
  Typography,
  useEditModal,
  useTranslation,
} from '@notify-frontend/common';
import { RecipientsModal } from './RecipientsModal';
import { BaseNotificationConfig } from '../../types';
import {
  useMsupplyUsers,
  useRecipientLists,
  useRecipients,
  useSqlRecipientLists,
} from 'packages/system/src/Recipients/api';

type RecipientFields = Pick<
  BaseNotificationConfig,
  'recipientIds' | 'recipientListIds' | 'sqlRecipientListIds' | 'msupplyUserIds'
>;

/** Who gets the notification, grouped by kind, each removable */
export const RecipientsPicker = ({
  draft,
  onUpdate,
}: {
  draft: BaseNotificationConfig;
  onUpdate: (patch: Partial<RecipientFields>) => void;
}) => {
  const t = useTranslation(['system', 'host']);
  const { isOpen, onClose, onOpen } = useEditModal();
  const { data: recipients } = useRecipients({ first: 1000 });
  const { data: recipientLists } = useRecipientLists({ first: 1000 });
  const { data: sqlRecipientLists } = useSqlRecipientLists({ first: 1000 });
  const { data: msupplyUsers } = useMsupplyUsers();

  const groups: {
    field: keyof RecipientFields;
    title: string;
    items: { id: string; name: string }[];
  }[] = [
    {
      field: 'recipientIds',
      title: t('recipients', { ns: 'host' }),
      items: recipients?.nodes ?? [],
    },
    {
      field: 'recipientListIds',
      title: t('recipient-lists', { ns: 'host' }),
      items: recipientLists?.nodes ?? [],
    },
    {
      field: 'sqlRecipientListIds',
      title: t('sql-recipient-lists', { ns: 'host' }),
      items: sqlRecipientLists?.nodes ?? [],
    },
    {
      field: 'msupplyUserIds',
      title: t('label.msupply-users'),
      items: msupplyUsers ?? [],
    },
  ];

  const total = groups.reduce((n, g) => n + draft[g.field].length, 0);

  return (
    <Box display="flex" flexDirection="column" gap={2}>
      {isOpen && (
        <RecipientsModal
          isOpen={isOpen}
          onClose={onClose}
          initialSelectedIds={groups.flatMap(g => draft[g.field])}
          setSelection={selection => onUpdate(selection)}
          recipientLists={recipientLists?.nodes ?? []}
          recipients={recipients?.nodes ?? []}
          sqlRecipientLists={sqlRecipientLists?.nodes ?? []}
          msupplyUsers={msupplyUsers ?? []}
        />
      )}
      {total === 0 && (
        <Typography sx={{ color: 'error.main' }}>
          {t('message.no-recipients-yet')}
        </Typography>
      )}
      {groups
        .filter(g => draft[g.field].length > 0)
        .map(g => (
          <Box key={g.field}>
            <Typography sx={{ fontSize: '12px', fontWeight: 700 }}>
              {g.title} ({draft[g.field].length})
            </Typography>
            <Box display="flex" flexWrap="wrap" gap={0.5} paddingTop={0.5}>
              {draft[g.field].map(id => (
                <Chip
                  key={id}
                  label={g.items.find(i => i.id === id)?.name ?? id}
                  onDelete={() =>
                    onUpdate({
                      [g.field]: draft[g.field].filter(x => x !== id),
                    })
                  }
                />
              ))}
            </Box>
          </Box>
        ))}
      <Box>
        <LoadingButton
          isLoading={false}
          startIcon={<PlusCircleIcon />}
          variant="outlined"
          onClick={() => onOpen()}
        >
          {t('label.add-recipients')}
        </LoadingButton>
      </Box>
    </Box>
  );
};
