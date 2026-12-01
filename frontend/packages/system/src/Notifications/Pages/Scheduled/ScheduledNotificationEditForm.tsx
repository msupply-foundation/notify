import React, { useState } from 'react';
import {
  BasicTextInput,
  Box,
  BufferedTextArea,
  DateTimeInput,
  Select,
  Typography,
  useQueryParamsState,
  useTranslation,
} from '@notify-frontend/common';
import { ScheduledNotification } from '../../types';
import { SqlQuerySelector } from '../../components';
import { useNotificationQueries } from 'packages/system/src/Queries/api';
import { validateTemplate } from './tera';
import {
  browserTimeZone,
  repeatOptions,
  scheduleSummary,
  utcOffsetLabel,
} from './scheduleOptions';

type ScheduledNotificationEditFormProps = {
  onUpdate: (patch: Partial<ScheduledNotification>) => void;
  draft: ScheduledNotification;
};

const FormRow = ({
  title,
  children,
}: {
  title: string;
  children: React.ReactNode;
}) => (
  <Box padding={1}>
    <Typography sx={{ fontWeight: 700, fontSize: '13px', marginBottom: '2px' }}>
      {title}
    </Typography>
    <Box paddingLeft={1}>{children}</Box>
  </Box>
);

export const ScheduledNotificationEditForm = ({
  onUpdate,
  draft,
}: ScheduledNotificationEditFormProps) => {
  const t = useTranslation('system');
  const [subjectTemplateError, setSubjectTemplateError] = useState<
    string | null
  >(null);
  const [bodyTemplateError, setBodyTemplateError] = useState<string | null>(
    null
  );

  const { queryParams } = useQueryParamsState();
  queryParams.first = 1000; // Set a high limit to ensure all queries are fetched, if we end up with over 1000 queries we'll need a new solution, or if this is too slow...

  const { data, isLoading } = useNotificationQueries(queryParams);

  const startTime = new Date(draft.scheduleStartTime);
  const timeZone = draft.scheduleTimeZone ?? browserTimeZone();
  const queries = data?.nodes ?? [];

  return (
    <Box paddingTop={1} width={'100%'} paddingRight={'14px'}>
      <FormRow title={t('label.details')}>
        <BasicTextInput
          autoFocus
          helperText={subjectTemplateError}
          error={!!subjectTemplateError}
          value={draft.subjectTemplate}
          required
          onChange={e => {
            onUpdate({
              subjectTemplate: e.target
                .value as ScheduledNotification['subjectTemplate'],
            });
            try {
              validateTemplate(e.target.value);
              setSubjectTemplateError(null);
            } catch (e) {
              setSubjectTemplateError(e as string);
            }
          }}
          label={t('label.subject-template')}
          InputLabelProps={{ shrink: true }}
          fullWidth
        />
      </FormRow>
      <FormRow title="">
        <BufferedTextArea
          helperText={bodyTemplateError}
          error={!!bodyTemplateError}
          required
          value={draft.bodyTemplate}
          onChange={e => {
            onUpdate({ bodyTemplate: e.target.value });
            try {
              validateTemplate(e.target.value);
              setBodyTemplateError(null);
            } catch (e) {
              setBodyTemplateError(e as string);
            }
          }}
          label={t('label.body-template')}
          InputProps={{
            sx: {
              backgroundColor: 'background.menu',
              textarea: {
                resize: 'vertical',
                overflow: 'scroll',
              },
            },
          }}
          InputLabelProps={{ shrink: true }}
          minRows={3}
          maxRows={10}
        />
      </FormRow>
      <Box padding={1}>
        <Typography sx={{ fontWeight: 700, fontSize: '13px' }}>
          {t('label.queries')}
        </Typography>
        <SqlQuerySelector
          allQueries={queries}
          selectedQueryIds={draft.notificationQueryIds}
          isLoading={isLoading}
          setSelection={props => {
            onUpdate(props as Partial<ScheduledNotification>);
          }}
          requiredQueryIds={draft.requiredQueryIds}
          setRequiredQueryIds={ids => {
            const patch = { requiredQueryIds: ids };
            onUpdate(patch as Partial<ScheduledNotification>);
          }}
        />
      </Box>
      <FormRow title={t('label.schedule')}>
        <Typography sx={{ fontSize: '10px' }}>
          {t('label.first-send')}
        </Typography>
        <Box display="flex" alignItems="center" gap={1}>
          <DateTimeInput
            onChange={d =>
              onUpdate({
                scheduleStartTime:
                  d as ScheduledNotification['scheduleStartTime'],
                // Repeats are worked out in the time zone the schedule is set in
                scheduleTimeZone: browserTimeZone(),
              })
            }
            date={draft.scheduleStartTime}
          />
          <Typography sx={{ fontSize: '12px' }}>
            {timeZone} ({utcOffsetLabel(startTime)})
          </Typography>
        </Box>
        <Typography sx={{ fontSize: '10px', paddingTop: 1 }}>
          {t('label.repeats')}
        </Typography>
        <Select
          value={draft.scheduleFrequency}
          disabled={false}
          onChange={e =>
            onUpdate({
              scheduleFrequency: e.target
                .value as ScheduledNotification['scheduleFrequency'],
              scheduleTimeZone: browserTimeZone(),
            })
          }
          options={repeatOptions(startTime)}
        />
        <Typography sx={{ fontSize: '12px', paddingTop: 1 }}>
          {scheduleSummary(draft.scheduleFrequency, startTime, timeZone)}
        </Typography>
        {!!draft.scheduleTimeZone &&
          draft.scheduleTimeZone !== browserTimeZone() && (
            <Typography sx={{ fontSize: '12px', color: 'warning.main' }}>
              {t('message.schedule-other-time-zone', {
                timeZone: draft.scheduleTimeZone,
              })}
            </Typography>
          )}
      </FormRow>
    </Box>
  );
};
