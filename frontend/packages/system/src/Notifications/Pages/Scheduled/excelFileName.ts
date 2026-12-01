import { FileNameDateFormat, ScheduledNotification } from '../../types';

const MONTHS = [
  'Jan',
  'Feb',
  'Mar',
  'Apr',
  'May',
  'Jun',
  'Jul',
  'Aug',
  'Sep',
  'Oct',
  'Nov',
  'Dec',
];

// Mirrors the backend's file name, so the preview matches what's sent
export const excelFileName = (
  draft: Pick<
    ScheduledNotification,
    'title' | 'fileNameDateFormat' | 'fileNameDatePosition'
  >,
  date: Date
): string => {
  const pad = (n: number) => String(n).padStart(2, '0');
  const d = pad(date.getDate());
  const m = pad(date.getMonth() + 1);
  const y = date.getFullYear();
  const formatted: Record<FileNameDateFormat, string> = {
    '': '',
    'DD-MM-YYYY': `${d}-${m}-${y}`,
    'YYYY-MM-DD': `${y}-${m}-${d}`,
    'MMM YYYY': `${MONTHS[date.getMonth()]} ${y}`,
  };
  const title = draft.title.replace(/[/\\:*?"<>|]/g, '-').trim() || 'Report';
  const dateText = formatted[draft.fileNameDateFormat] ?? '';
  if (!dateText) return `${title}.xlsx`;
  return draft.fileNameDatePosition === 'start'
    ? `${dateText} - ${title}.xlsx`
    : `${title} - ${dateText}.xlsx`;
};
