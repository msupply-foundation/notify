import {
  FilterSelectionInput,
  useGql,
  useMutation,
  useQuery,
  useQueryClient,
} from '@notify-frontend/common';
import { getSdk } from '../operations.generated';
import { NOTIFICATION_FILTERS } from '../../../cacheKeys';

// Report filters set up on the Queries page
export const useNotificationFilters = () => {
  const { client } = useGql();
  const sdk = getSdk(client);
  return useQuery([NOTIFICATION_FILTERS], async () => {
    const response = await sdk.NotificationFilters();
    return response?.notificationFilters ?? [];
  });
};

// A filter's options, narrowed by what's picked for its parents
export const useNotificationFilterOptions = (
  filterId: string,
  selections: FilterSelectionInput[],
  enabled = true
) => {
  const { client } = useGql();
  const sdk = getSdk(client);
  return useQuery(
    [NOTIFICATION_FILTERS, 'options', filterId, JSON.stringify(selections)],
    async () => {
      const response = await sdk.NotificationFilterOptions({
        filterId,
        selections,
      });
      return response?.notificationFilterOptions ?? [];
    },
    { enabled, retry: false }
  );
};

export const useUpsertNotificationFilter = () => {
  const { client } = useGql();
  const sdk = getSdk(client);
  const queryClient = useQueryClient();
  return useMutation(sdk.UpsertNotificationFilter, {
    onSettled: () => queryClient.invalidateQueries(NOTIFICATION_FILTERS),
  });
};

export const useDeleteNotificationFilter = () => {
  const { client } = useGql();
  const sdk = getSdk(client);
  const queryClient = useQueryClient();
  return useMutation(sdk.DeleteNotificationFilter, {
    onSettled: () => queryClient.invalidateQueries(NOTIFICATION_FILTERS),
  });
};

// Filter values for testing SQL, as a real send would get them
export const useNotificationFilterTestValues = () => {
  const { client } = useGql();
  const sdk = getSdk(client);
  return useMutation(sdk.NotificationFilterTestValues);
};
