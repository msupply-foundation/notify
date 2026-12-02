import {
  useGql,
  useMutation,
  useQuery,
  useQueryClient,
} from '@notify-frontend/common';
import { getSdk } from '../operations.generated';
import { NOTIFICATION_CONFIGS, VERSIONS } from '../../../cacheKeys';

// Saved versions of a report, newest first
export const useReportVersions = (id: string, enabled: boolean) => {
  const { client } = useGql();
  const sdk = getSdk(client);
  return useQuery(
    [VERSIONS, 'report', id],
    async () => (await sdk.reportVersions({ id })).reportVersions,
    { enabled }
  );
};

export const useRestoreReportVersion = () => {
  const { client } = useGql();
  const sdk = getSdk(client);
  const queryClient = useQueryClient();
  return useMutation(sdk.restoreReportVersion, {
    onSettled: () => {
      queryClient.invalidateQueries(NOTIFICATION_CONFIGS);
      queryClient.invalidateQueries(VERSIONS);
    },
  });
};
