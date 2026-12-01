import { useGql, useMutation } from '@notify-frontend/common';
import { getSdk } from '../operations.generated';

// Runs on demand (Preview button), so a mutation-style hook
export const usePreviewScheduledNotification = () => {
  const { client } = useGql();
  const sdk = getSdk(client);
  return useMutation(sdk.PreviewScheduledNotification);
};

export const useSendTestScheduledNotification = () => {
  const { client } = useGql();
  const sdk = getSdk(client);
  return useMutation(sdk.SendTestScheduledNotification);
};
