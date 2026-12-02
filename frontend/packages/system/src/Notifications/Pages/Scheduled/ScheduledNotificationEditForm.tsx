import React, { useEffect, useState } from 'react';
import Alert from '@mui/material/Alert';
import Tab from '@mui/material/Tab';
import Tabs from '@mui/material/Tabs';
import {
  BasicTextInput,
  Box,
  BufferedTextArea,
  DateTimeInput,
  Select,
  Typography,
  LoadingButton,
  useNotification,
  useQueryParamsState,
  useTranslation,
} from '@notify-frontend/common';
import { MessageSquareIcon, VisibilityIcon } from '@common/icons';
import { PreviewContent, ScheduledPreview } from './ReportPreview';
import { RecipientsPicker } from '../Base/RecipientsPicker';
import { buildScheduledNotificationDraft } from './parseConfig';
import {
  usePreviewScheduledNotification,
  useSendTestScheduledNotification,
} from '../../api/hooks';
import {
  FileNameDateFormat,
  ScheduledNotification,
  ScheduledOutput,
} from '../../types';
import { SqlQuerySelector } from '../../components';
import { useNotificationQueries } from 'packages/system/src/Queries/api';
import { validateTemplate } from './tera';
import {
  ExcelTabsSelect,
  ReportFilterBar,
  useReportFilters,
  WhoSeesWhatSelect,
} from './ReportFilters';
import { excelFileName } from './excelFileName';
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
  <Box
    padding={2.5}
    marginTop={1}
    marginBottom={2}
    sx={{
      border: 1,
      borderColor: 'divider',
      borderRadius: '12px',
      backgroundColor: 'background.paper',
    }}
  >
    {title && (
      <Typography sx={{ fontWeight: 700, fontSize: '15px', marginBottom: 1.5 }}>
        {title}
      </Typography>
    )}
    <Box display="flex" flexDirection="column" gap={1.5}>
      {children}
    </Box>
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
  const usedFilters = useReportFilters(draft, queries);

  // Parameter names across all parameter sets, for naming tabs
  const parameterNames = Array.from(
    new Set(
      (Array.isArray(draft.parsedParameters) ? draft.parsedParameters : [])
        .flatMap(set => Object.keys(set ?? {}))
        .concat(draft.requiredParameters ?? [])
    )
  );

  const { success, error } = useNotification();
  const { mutateAsync: runPreview, isLoading: isPreviewLoading } =
    usePreviewScheduledNotification();
  const { mutateAsync: sendTest, isLoading: isSendingTest } =
    useSendTestScheduledNotification();
  const [preview, setPreview] = useState<ScheduledPreview | null>(null);
  const [tab, setTab] = useState<TabKey>('data');

  const onPreview = async () => {
    setPreview(null);
    try {
      const result = await runPreview({
        draft: buildScheduledNotificationDraft(draft),
      });
      setPreview(result.previewScheduledNotification);
    } catch (e) {
      error((e as Error).message)();
    }
  };

  // Data tab: preview again shortly after queries or filters change
  const dataKey = JSON.stringify([
    draft.notificationQueryIds,
    draft.filterSelections,
    draft.splitByFilterId,
    draft.parameters,
  ]);
  useEffect(() => {
    if (tab !== 'data' || !draft.notificationQueryIds.length) return;
    const timer = setTimeout(onPreview, 600);
    return () => clearTimeout(timer);
  }, [tab, dataKey]);

  const goTo = (key: TabKey) => {
    setTab(key);
    // The preview is of what's set up now
    if (key === 'preview') onPreview();
  };

  // What's missing, per tab
  const problems: Record<TabKey, string[]> = {
    data: [
      ...(draft.output === 'excel' && !draft.notificationQueryIds.length
        ? [t('message.tab-needs-query')]
        : []),
    ],
    email: [
      ...(!draft.subjectTemplate || subjectTemplateError
        ? [t('message.tab-needs-subject')]
        : []),
      ...(!draft.bodyTemplate || bodyTemplateError
        ? [t('message.tab-needs-body')]
        : []),
    ],
    recipients: [
      ...(!draft.recipientIds.length &&
      !draft.recipientListIds.length &&
      !draft.sqlRecipientListIds.length &&
      !draft.msupplyUserIds.length
        ? [t('message.tab-needs-recipients')]
        : []),
    ],
    schedule: [
      ...(!!draft.failureAlertEmail && !isEmail(draft.failureAlertEmail)
        ? [t('message.invalid-email')]
        : []),
    ],
    preview: [],
  };
  const tabLabel = (key: TabKey, n: number) =>
    `${n} ${t(TAB_LABELS[key])}${
      key === 'preview' ? '' : problems[key].length ? ' !' : ' ✓'
    }`;
  const missing = TAB_KEYS.filter(k => problems[k].length);

  // Sends only to the logged-in user; doesn't change the next send
  const onSendTest = async () => {
    try {
      const result = await sendTest({
        draft: buildScheduledNotificationDraft(draft),
      });
      success(
        t('message.test-sent', {
          address: result.sendTestScheduledNotification.sentTo,
        })
      )();
    } catch (e) {
      error((e as Error).message)();
    }
  };

  return (
    <Box paddingTop={2} paddingBottom={3} width={'100%'} paddingRight={'14px'}>
      {usedFilters.length > 0 && (
        <Box paddingBottom={3}>
          <ReportFilterBar
            draft={draft}
            onUpdate={onUpdate}
            used={usedFilters}
          />
        </Box>
      )}
      <Box
        sx={{
          border: 1,
          borderColor: 'divider',
          borderRadius: '16px',
          backgroundColor: 'background.paper',
          boxShadow: theme => theme.shadows[1],
          overflow: 'hidden',
        }}
      >
        <Tabs
          value={tab}
          onChange={(_, key) => goTo(key)}
          variant="scrollable"
          sx={{
            backgroundColor: 'background.menu',
            borderBottom: 1,
            borderColor: 'divider',
            minHeight: 56,
            '& .MuiTabs-indicator': { height: 3 },
          }}
        >
          {TAB_KEYS.map((key, i) => (
            <Tab
              key={key}
              value={key}
              label={tabLabel(key, i + 1)}
              sx={{
                minHeight: 56,
                paddingX: 3,
                ...(problems[key].length ? { color: 'error.main' } : {}),
                '&.Mui-selected': {
                  backgroundColor: 'background.paper',
                  fontWeight: 700,
                },
              }}
            />
          ))}
        </Tabs>
        {missing.length > 0 && (
          <Alert severity="warning" sx={{ margin: 3, marginBottom: 0 }}>
            {t('message.tabs-missing')}{' '}
            {missing.map(k => problems[k].join(', ')).join('; ')}
          </Alert>
        )}
        <Box padding={3}>
          {tab === 'data' && (
            <Box>
              <FormRow title={t('label.queries')}>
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
              </FormRow>
              {draft.notificationQueryIds.length > 0 && (
                <FormRow title={t('label.data-preview')}>
                  <Box>
                    <LoadingButton
                      isLoading={isPreviewLoading}
                      onClick={onPreview}
                      startIcon={<VisibilityIcon />}
                      variant="outlined"
                    >
                      {t('button.refresh-preview')}
                    </LoadingButton>
                  </Box>
                  <PreviewContent
                    isLoading={isPreviewLoading}
                    preview={preview}
                    dataOnly
                  />
                </FormRow>
              )}
            </Box>
          )}

          {tab === 'email' && (
            <Box>
              <FormRow title={t('label.what-to-send')}>
                <Select
                  value={draft.output}
                  onChange={e =>
                    onUpdate({ output: e.target.value as ScheduledOutput })
                  }
                  options={[
                    { label: t('label.output-message'), value: 'message' },
                    { label: t('label.output-excel'), value: 'excel' },
                  ]}
                />
                <Typography sx={{ fontSize: '12px', paddingTop: 0.5 }}>
                  {draft.output === 'excel'
                    ? t('message.output-excel')
                    : t('message.output-message')}
                </Typography>
                {draft.output === 'excel' && (
                  <Box display="flex" flexWrap="wrap" gap={2} paddingTop={1}>
                    <Box>
                      <Typography sx={{ fontSize: '10px' }}>
                        {t('label.file-name-date')}
                      </Typography>
                      <Select
                        value={draft.fileNameDateFormat}
                        onChange={e =>
                          onUpdate({
                            fileNameDateFormat: e.target
                              .value as FileNameDateFormat,
                          })
                        }
                        options={[
                          { label: t('label.file-name-date-none'), value: '' },
                          { label: 'DD-MM-YYYY', value: 'DD-MM-YYYY' },
                          { label: 'YYYY-MM-DD', value: 'YYYY-MM-DD' },
                          { label: 'MMM YYYY', value: 'MMM YYYY' },
                        ]}
                      />
                    </Box>
                    {draft.fileNameDateFormat !== '' && (
                      <Box>
                        <Typography sx={{ fontSize: '10px' }}>
                          {t('label.file-name-date-position')}
                        </Typography>
                        <Select
                          value={draft.fileNameDatePosition}
                          onChange={e =>
                            onUpdate({
                              fileNameDatePosition: e.target.value as
                                | 'start'
                                | 'end',
                            })
                          }
                          options={[
                            {
                              label: t('label.file-name-date-end'),
                              value: 'end',
                            },
                            {
                              label: t('label.file-name-date-start'),
                              value: 'start',
                            },
                          ]}
                        />
                      </Box>
                    )}
                    {!draft.perRecipientFilterId && (
                      <ExcelTabsSelect
                        draft={draft}
                        onUpdate={onUpdate}
                        used={usedFilters}
                      />
                    )}
                    {parameterNames.length > 0 && (
                      <Box>
                        <Typography sx={{ fontSize: '10px' }}>
                          {t('label.tab-name-parameter')}
                        </Typography>
                        <Select
                          value={draft.tabNameParameter ?? ''}
                          onChange={e =>
                            onUpdate({
                              tabNameParameter: e.target.value || null,
                            })
                          }
                          options={[
                            { label: t('label.tab-name-none'), value: '' },
                            ...parameterNames.map(name => ({
                              label: name,
                              value: name,
                            })),
                          ]}
                        />
                      </Box>
                    )}
                    <Box flexBasis="100%">
                      <Typography sx={{ fontSize: '12px' }}>
                        {t('label.file-name-preview')}:{' '}
                        <strong>{excelFileName(draft, new Date())}</strong>
                      </Typography>
                      {parameterNames.length > 0 && (
                        <Typography sx={{ fontSize: '12px' }}>
                          {t('message.tab-name-parameter')}
                        </Typography>
                      )}
                    </Box>
                  </Box>
                )}
              </FormRow>
              <FormRow title={t('label.details')}>
                <BasicTextInput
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
            </Box>
          )}

          {tab === 'recipients' && (
            <Box display="flex" flexDirection="column" gap={3}>
              <RecipientsPicker draft={draft} onUpdate={onUpdate} />
              <WhoSeesWhatSelect
                draft={draft}
                onUpdate={onUpdate}
                used={usedFilters}
              />
            </Box>
          )}

          {tab === 'schedule' && (
            <Box>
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
                  {scheduleSummary(
                    draft.scheduleFrequency,
                    startTime,
                    timeZone
                  )}
                </Typography>
                {!!draft.scheduleTimeZone &&
                  draft.scheduleTimeZone !== browserTimeZone() && (
                    <Typography
                      sx={{ fontSize: '12px', color: 'warning.main' }}
                    >
                      {t('message.schedule-other-time-zone', {
                        timeZone: draft.scheduleTimeZone,
                      })}
                    </Typography>
                  )}
              </FormRow>
              <FormRow title={t('label.failure-alerts')}>
                <BasicTextInput
                  value={draft.failureAlertEmail ?? ''}
                  onChange={e =>
                    onUpdate({
                      failureAlertEmail: e.target.value.trim() || null,
                    })
                  }
                  error={
                    !!draft.failureAlertEmail &&
                    !isEmail(draft.failureAlertEmail)
                  }
                  helperText={
                    !!draft.failureAlertEmail &&
                    !isEmail(draft.failureAlertEmail)
                      ? t('message.invalid-email')
                      : t('message.failure-alerts-help')
                  }
                  label={t('label.failure-alert-email')}
                  InputLabelProps={{ shrink: true }}
                  fullWidth
                />
              </FormRow>
            </Box>
          )}

          {tab === 'preview' && (
            <Box display="flex" flexDirection="column" gap={2}>
              <Box display="flex" gap={1}>
                <LoadingButton
                  isLoading={isPreviewLoading}
                  onClick={onPreview}
                  startIcon={<VisibilityIcon />}
                  variant="outlined"
                >
                  {t('button.refresh-preview')}
                </LoadingButton>
                <LoadingButton
                  isLoading={isSendingTest}
                  onClick={onSendTest}
                  disabled={isPreviewLoading || !!preview?.error}
                  startIcon={<MessageSquareIcon />}
                >
                  {t('button.send-test-to-me')}
                </LoadingButton>
              </Box>
              <PreviewContent isLoading={isPreviewLoading} preview={preview} />
            </Box>
          )}
        </Box>
      </Box>
    </Box>
  );
};

type TabKey = 'data' | 'email' | 'recipients' | 'schedule' | 'preview';
const TAB_KEYS: TabKey[] = [
  'data',
  'email',
  'recipients',
  'schedule',
  'preview',
];
const TAB_LABELS = {
  data: 'label.tab-data',
  email: 'label.tab-email',
  recipients: 'label.tab-recipients',
  schedule: 'label.tab-schedule',
  preview: 'label.preview',
} as const;

const isEmail = (value: string) => /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(value);
