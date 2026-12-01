import { ConfigKind, ConfigStatus } from '@notify-frontend/common';
import { DEFAULT_BODY, parseScheduledNotificationConfig } from './parseConfig';

const row = (configurationData: string) => ({
  __typename: 'NotificationConfigNode' as const,
  id: 'n1',
  title: 'Monthly stock report',
  kind: ConfigKind.Scheduled,
  configurationData,
  status: ConfigStatus.Disabled,
  parameters: '[]',
  parameterQueryId: null,
  recipientIds: [],
  recipientListIds: [],
  sqlRecipientListIds: [],
  msupplyUserIds: [],
  nextDueDatetime: null,
  lastRunDatetime: null,
  lastFailure: null,
});

describe('parseScheduledNotificationConfig', () => {
  it('gives a new report a ready-made subject and message', () => {
    const parsed = parseScheduledNotificationConfig(row('{}'), () => {});
    expect(parsed?.subjectTemplate).toBe('Monthly stock report');
    expect(parsed?.bodyTemplate).toBe(DEFAULT_BODY);
  });

  it("keeps a saved report's own subject and message", () => {
    const parsed = parseScheduledNotificationConfig(
      row('{"subjectTemplate":"Mine","bodyTemplate":"Body"}'),
      () => {}
    );
    expect(parsed?.subjectTemplate).toBe('Mine');
    expect(parsed?.bodyTemplate).toBe('Body');
  });
});
