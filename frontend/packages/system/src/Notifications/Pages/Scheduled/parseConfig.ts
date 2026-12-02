import {
  ConfigKind,
  ConfigStatus,
  CreateNotificationConfigInput,
  ScheduledNotificationDraftInput,
  UpdateNotificationConfigInput,
} from '@common/types';
import { NotificationConfigRowFragment } from '../../api';
import { ScheduledNotification } from '../../types';
import { FnUtils, TeraUtils } from '@common/utils';

export function parseScheduledNotificationConfig(
  config: NotificationConfigRowFragment | null,
  showError: () => void
): ScheduledNotification | null {
  if (!config) return null;
  try {
    const { configurationData, ...rest } = config;
    const parsed = JSON.parse(configurationData);
    // A new report starts with a ready-made subject and message
    const isNew = Object.keys(parsed).length === 0;

    return {
      ...defaultSchedulerNotification,
      ...(isNew
        ? { subjectTemplate: config.title, bodyTemplate: DEFAULT_BODY }
        : {}),
      ...parsed,
      ...rest,
    };
  } catch (e) {
    showError();
    // There's not much the user can do, except contact support or input the data again
    // and hope it saves in such a way that we can parse it next time!
    // The missing fields will be populated by default values in the edit modal, but we'll return
    // the base NotificationConfig data that is still usable:
    return {
      ...defaultSchedulerNotification,
      id: config.id,
      title: config.title,
      kind: config.kind,
    };
  }
}

/** Plain text; {{ recipient.name }} is filled in for each recipient */
export const DEFAULT_BODY =
  'Hello {{ recipient.name }},\n\nHere is your scheduled report.\n\nThis email was sent automatically by mSupply Notify.';

export const defaultSchedulerNotification: ScheduledNotification = {
  id: FnUtils.generateUUID(),
  title: '',
  kind: ConfigKind.Scheduled,
  nextDueDatetime: null, // We always want this to be null, unless triggering a 'run now' action
  recipientListIds: [],
  recipientIds: [],
  sqlRecipientListIds: [],
  msupplyUserIds: [],
  parameters: '[]',
  parameterQueryId: null,
  parsedParameters: [],
  requiredParameters: [],
  scheduleFrequency: 'daily',
  scheduleStartTime: new Date(),
  subjectTemplate: '',
  bodyTemplate: '',
  notificationQueryIds: [],
  requiredQueryIds: [],
  failureAlertEmail: null,
  output: 'message',
  fileNameDateFormat: 'YYYY-MM-DD',
  fileNameDatePosition: 'end',
  tabNameParameter: null,
  filterSelections: {},
  splitByFilterId: null,
  scheduleTimeZone: null,
  perRecipientFilterId: null,
  status: ConfigStatus.Disabled,
};

export function buildScheduledNotificationInputs(
  config: ScheduledNotification
): {
  create: CreateNotificationConfigInput;
  update: UpdateNotificationConfigInput;
} {
  const params = [];
  if (!Array.isArray(config.parsedParameters)) {
    config.parsedParameters = [config.parsedParameters];
  }
  for (const param of config.parsedParameters) {
    params.push(TeraUtils.keyedParamsAsTeraParams(param));
  }

  const input = {
    id: config.id,
    title: config.title,
    configurationData: JSON.stringify(config),
    status: config.status,
    parameters: JSON.stringify(params),
    parameterQueryId: config.parameterQueryId,
    recipientIds: config.recipientIds,
    recipientListIds: config.recipientListIds,
    sqlRecipientListIds: config.sqlRecipientListIds,
    msupplyUserIds: config.msupplyUserIds,
    nextDueDatetime: config.nextDueDatetime,
  };
  return {
    create: { ...input, kind: config.kind },
    update: input,
  };
}

/** The notification as it is on screen, for preview and test send */
export function buildScheduledNotificationDraft(
  config: ScheduledNotification
): ScheduledNotificationDraftInput {
  const { update } = buildScheduledNotificationInputs(config);
  return {
    id: update.id,
    configurationData: update.configurationData ?? '{}',
    parameters: update.parameters ?? '[]',
    parameterQueryId: update.parameterQueryId,
    recipientIds: update.recipientIds ?? [],
    recipientListIds: update.recipientListIds ?? [],
    sqlRecipientListIds: update.sqlRecipientListIds ?? [],
  };
}
