import { NotificationConfigRowFragment } from './api';
import { KeyedParams } from '@common/utils';
import { LocaleKey, TypedTFunction } from '@common/intl';

export enum ReminderUnits {
  MINUTES = 'minutes',
  HOURS = 'hours',
}

export function getReminderUnitsFromString(str: string): ReminderUnits {
  switch (str) {
    case 'minutes':
      return ReminderUnits.MINUTES;
    case 'hours':
      return ReminderUnits.HOURS;
    default:
      throw new Error(`Invalid reminder units: ${str}`);
  }
}

export function getReminderUnitsAsOptions(
  t: TypedTFunction<LocaleKey>,
  count?: number
): {
  label: string;
  value: string;
}[] {
  return [
    {
      label: t('label.minutes', { count: count }),
      value: ReminderUnits.MINUTES,
    },
    { label: t('label.hours', { count: count }), value: ReminderUnits.HOURS },
  ];
}

type BaseConfig = Pick<
  NotificationConfigRowFragment,
  | 'id'
  | 'kind'
  | 'title'
  | 'status'
  | 'parameters'
  | 'parameterQueryId'
  | 'recipientIds'
  | 'recipientListIds'
  | 'sqlRecipientListIds'
  | 'msupplyUserIds'
>;

export interface BaseNotificationConfig extends BaseConfig {
  parsedParameters: KeyedParams[];
  requiredParameters: string[];
  nextDueDatetime: string | null; // Date string in ISO format
}

export interface CCNotification extends BaseNotificationConfig {
  highTemp: boolean;
  highTempThreshold: number;
  lowTemp: boolean;
  lowTempThreshold: number;
  confirmOk: boolean;
  noData: boolean;
  noDataInterval: number;
  noDataIntervalUnits: ReminderUnits;
  remind: boolean;
  reminderInterval: number;
  reminderUnits: ReminderUnits;
  locationIds: string[];
  sensorIds: string[];
}

export interface ScheduledNotification extends BaseNotificationConfig {
  scheduleFrequency: string;
  scheduleStartTime: Date;
  subjectTemplate: string;
  bodyTemplate: string;
  notificationQueryIds: string[];
  requiredQueryIds: string[];
  /** Who is told when this report fails; the server default when empty */
  failureAlertEmail: string | null;
  output: ScheduledOutput;
  fileNameDateFormat: FileNameDateFormat;
  fileNameDatePosition: 'start' | 'end';
  tabNameParameter: string | null;
  /** What's picked for each report filter, by filter id */
  filterSelections: Record<string, FilterSelection>;
  /** One Excel tab (or email) per picked value of this filter */
  splitByFilterId: string | null;
  /** IANA time zone the schedule was set in, e.g. Pacific/Tongatapu */
  scheduleTimeZone: string | null;
  /** Each person sees only their own values of this filter */
  perRecipientFilterId: string | null;
}

export type ScheduledOutput = 'message' | 'excel';
export type FileNameDateFormat = '' | 'DD-MM-YYYY' | 'YYYY-MM-DD' | 'MMM YYYY';

/** Picks for one report filter; `all` is worked out again at each send */
export interface FilterSelection {
  all: boolean;
  values: string[];
}
