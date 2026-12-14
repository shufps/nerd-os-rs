export interface ISystemV2Network {
    hostname: string;
    ssid: string;
    macAddr: string;
    ipAddr: string;
    wifiStatus: string;
    wifiRSSI: number;
    /** connected via Ethernet: WiFi is stopped (no SSID or RSSI) */
    ethernet?: boolean;
    /** the NTP server in use, e.g. "192.168.0.1 (DHCP)" (empty: not started) */
    ntpServer?: string;
    timeSynced?: boolean;
}

export interface ISystemV2Memory {
    freeHeap: number;
    freeHeapInt: number;
}

export interface ISystemV2 {
    deviceModel: string;
    asicModel: string;
    version: string;
    uptimeSeconds: number;
    /** 'running' | 'pausing' | 'paused' | 'resuming' */
    miningState?: string;
    lastResetReason: string;
    network: ISystemV2Network;
    memory: ISystemV2Memory;
}
