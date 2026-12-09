import { createContext } from 'react';
import type { VersionCode } from '../api/types';

/** The game version the accounts on screen belong to, for its class colours (Classic Era's Shaman differs). */
export const VersionCodeContext = createContext<VersionCode>('wow');
