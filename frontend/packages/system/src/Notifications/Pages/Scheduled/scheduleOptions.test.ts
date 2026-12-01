import {
  repeatOptions,
  scheduleSummary,
  utcOffsetLabel,
} from './scheduleOptions';

describe('repeatOptions', () => {
  const labels = (d: Date) => repeatOptions(d).map(o => o.label);

  it('words options from a mid-month date', () => {
    // Saturday 15 Aug 2026
    expect(labels(new Date(2026, 7, 15, 8, 0))).toEqual([
      'Daily',
      'Weekly on Saturday',
      'Every 2 weeks on Saturday',
      'Monthly on the 15th',
      'Every 3 months on the 15th',
      'Yearly on 15 August',
    ]);
  });

  it('uses "last day" for the end of a month', () => {
    const options = labels(new Date(2026, 9, 31, 8, 0));
    expect(options[3]).toBe('Monthly on the last day');
    expect(options[4]).toBe('Every 3 months on the last day');
    // 30 Sep is the last day of September
    expect(labels(new Date(2026, 8, 30))[3]).toBe('Monthly on the last day');
  });

  it('uses the right ordinal suffixes', () => {
    expect(labels(new Date(2026, 0, 1))[3]).toBe('Monthly on the 1st');
    expect(labels(new Date(2026, 0, 2))[3]).toBe('Monthly on the 2nd');
    expect(labels(new Date(2026, 0, 3))[3]).toBe('Monthly on the 3rd');
    expect(labels(new Date(2026, 0, 11))[3]).toBe('Monthly on the 11th');
    expect(labels(new Date(2026, 0, 22))[3]).toBe('Monthly on the 22nd');
  });
});

describe('scheduleSummary', () => {
  it('describes the schedule with its time zone', () => {
    const start = new Date(2026, 9, 31, 8, 5);
    expect(scheduleSummary('monthly', start, 'Pacific/Tongatapu')).toBe(
      `Monthly on the last day at 08:05 (Pacific/Tongatapu, ${utcOffsetLabel(
        start
      )})`
    );
  });

  it('formats UTC offsets', () => {
    expect(utcOffsetLabel(new Date(2026, 0, 1))).toMatch(
      /^UTC[+-]\d{2}:\d{2}$/
    );
  });
});
