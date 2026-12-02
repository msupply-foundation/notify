import React from 'react';
import { Box, DetailPanelPortal, PanelLabel, PanelRow, SaveIcon } from '@common/ui';
import { BufferedTextInput, DetailPanelSection, IconButton } from '@common/components';
import { KeyedParams } from '@common/utils';
import { useTranslation } from '@common/intl';

export interface ParamsPanelProps {
  /** Typed parameters (filter keys excluded) */
  params: string[];
  queryParams: KeyedParams;
  onUpdateQueryParams: (key: string, value: string) => void;
  userQueryParameters: KeyedParams | null;
  setUserQueryParameters: (queryParams: KeyedParams) => void;
}

export const SidePanel = ({
  params,
  queryParams,
  onUpdateQueryParams,
  userQueryParameters,
  setUserQueryParameters
}: ParamsPanelProps) => {
  const t = useTranslation('system');
  const onSaveInLocalStorage = (queryParams: KeyedParams) => {
    setUserQueryParameters(queryParams);
  };

  const paramEditor = (
    <DetailPanelSection 
      title={t('label.parameters')}
      actionButtons={
        <>
          <IconButton
            onClick={() => onSaveInLocalStorage(queryParams)}
            icon={<SaveIcon />}
            label={t('label.parameters-save-local')}
          />
        </>
      }
    >
      {params.length === 0 ? (
        <PanelRow>
          <PanelLabel>{t('message.no-parameters')}</PanelLabel>
        </PanelRow>
      ) : (
        <>
          {params.map(param => {
            return (
              <Box key={`param-${param}`} paddingBottom={2}>
                <PanelRow>
                  <PanelLabel>{param}</PanelLabel>
                </PanelRow>
                <PanelRow>
                  <BufferedTextInput
                    sx={{ flex: 1 }}
                    InputProps={{
                      sx: {
                        backgroundColor: 'white',
                      },
                    }}
                    value={(userQueryParameters?? queryParams)[param ?? '']}
                    onChange={e =>
                      onUpdateQueryParams(param ?? '', e.target.value)
                    }
                  />
                </PanelRow>
              </Box>
            );
          })}
        </>
      )}
    </DetailPanelSection>
  );

  return <DetailPanelPortal>{paramEditor}</DetailPanelPortal>;
};
