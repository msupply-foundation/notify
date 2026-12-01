// Repeat options worded from the first send date, and time zone labels.
// Repeats are worked out on the server in the time zone the schedule was set in.

export type ScheduleFrequency =
  | 'daily'
  | 'weekly'
  | 'fortnightly'
  | 'monthly'
  | 'quarterly'
  | 'yearly';

const WEEKDAYS = [
  'Sunday',
  'Monday',
  'Tuesday',
  'Wednesday',
  'Thursday',
  'Friday',
  'Saturday',
];
const MONTHS = [
  'January',
  'February',
  'March',
  'April',
  'May',
  'June',
  'July',
  'August',
  'September',
  'October',
  'November',
  'December',
];

const ordinal = (n: number) => {
  const v = n % 100;
  if (v >= 11 && v <= 13) return `${n}th`;
  return `${n}${['th', 'st', 'nd', 'rd'][n % 10] ?? 'th'}`;
};

const isLastDayOfMonth = (d: Date) =>
  new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate() === d.getDate();

/** Repeat choices worded from the first send date, e.g. "Monthly on the last day" */
export const repeatOptions = (
  start: Date
): { value: ScheduleFrequency; label: string }[] => {
  const weekday = WEEKDAYS[start.getDay()];
  const day = isLastDayOfMonth(start) ? 'last day' : ordinal(start.getDate());
  return [
    { value: 'daily', label: 'Daily' },
    { value: 'weekly', label: `Weekly on ${weekday}` },
    { value: 'fortnightly', label: `Every 2 weeks on ${weekday}` },
    { value: 'monthly', label: `Monthly on the ${day}` },
    { value: 'quarterly', label: `Every 3 months on the ${day}` },
    {
      value: 'yearly',
      label: `Yearly on ${start.getDate()} ${MONTHS[start.getMonth()]}`,
    },
  ];
};

/** This browser's time zone, e.g. Pacific/Tongatapu */
export const browserTimeZone = (): string =>
  Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';

/** e.g. UTC+13:00, for the given date in this browser */
export const utcOffsetLabel = (date: Date): string => {
  const minutes = -date.getTimezoneOffset();
  const sign = minutes >= 0 ? '+' : '-';
  const abs = Math.abs(minutes);
  const pad = (n: number) => String(n).padStart(2, '0');
  return `UTC${sign}${pad(Math.floor(abs / 60))}:${pad(abs % 60)}`;
};

/** e.g. "Monthly on the last day at 08:00 (Pacific/Tongatapu, UTC+13:00)" */
export const scheduleSummary = (
  frequency: string,
  start: Date,
  timeZone: string
): string => {
  const repeat =
    repeatOptions(start).find(o => o.value === frequency)?.label ?? frequency;
  const pad = (n: number) => String(n).padStart(2, '0');
  const time = `${pad(start.getHours())}:${pad(start.getMinutes())}`;
  return `${repeat} at ${time} (${timeZone}, ${utcOffsetLabel(start)})`;
};
