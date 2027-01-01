/** GET /api/v2/insights */
export interface IInsightsChip {
    hashRate: number;       // GH/s
    errorHashRate: number;  // GH/s
    temp: number;           // °C, 0 without chip temperatures
    shares: number;         // nonces at the virtual difficulty
    domains: number[];      // GH/s per hash domain
}

export interface IInsightsPool {
    active: boolean;
    protocol: number;
    poolDifficulty: number;
    networkDifficulty: number;
    bestSessionDiff: number;
    accepted: number;
    pingRtt: number;
    pingLoss: number;
}

/** The best nonce of each 5 s history sample (present when `ts` was given). */
export interface IInsightsHistory {
    timestamps: number[];   // ms, relative to timestampBase
    bestDiff: number[];     // 0: no nonce in that sample
    bestChip: number[];     // -1: none
    timestampBase: number;  // client ms (the request's ts)
    hasMore: boolean;
}

export interface IInsights {
    shutdown: boolean;
    hashRate: number;
    virtualDiff: number;
    virtualShares: number;
    targetSeconds: number;
    chips: IInsightsChip[];
    power: {
        watts: number;
        voltage: number;
        coreVoltage: number;
        currentA: number;
        vrTemp: number;
        asicTemp: number;
    };
    pools: IInsightsPool[];
    history?: IInsightsHistory;
}
