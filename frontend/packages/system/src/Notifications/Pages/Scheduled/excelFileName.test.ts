import { excelFileName } from './excelFileName';

// Same cases as the backend's test_excel_file_name, so the preview matches what's sent
describe('excelFileName', () => {
  const date = new Date(2026, 11, 1, 8, 0);
  const base = { title: 'Monthly stock report' };

  it('puts the date after the title', () => {
    expect(
      excelFileName(
        {
          ...base,
          fileNameDateFormat: 'YYYY-MM-DD',
          fileNameDatePosition: 'end',
        },
        date
      )
    ).toBe('Monthly stock report - 2026-12-01.xlsx');
  });

  it('puts the date before the title', () => {
    expect(
      excelFileName(
        {
          ...base,
          fileNameDateFormat: 'DD-MM-YYYY',
          fileNameDatePosition: 'start',
        },
        date
      )
    ).toBe('01-12-2026 - Monthly stock report.xlsx');
  });

  it('uses the month name', () => {
    expect(
      excelFileName(
        {
          ...base,
          fileNameDateFormat: 'MMM YYYY',
          fileNameDatePosition: 'end',
        },
        date
      )
    ).toBe('Monthly stock report - Dec 2026.xlsx');
  });

  it('replaces characters not allowed in file names', () => {
    expect(
      excelFileName(
        {
          title: 'Stock: CMW/NRH',
          fileNameDateFormat: '',
          fileNameDatePosition: 'end',
        },
        date
      )
    ).toBe('Stock- CMW-NRH.xlsx');
  });
});
