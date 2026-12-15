export interface IIdentifyV2 {
    deviceModel: string;
    defaultTheme: string;
    otp: boolean;
    apActive: boolean;
    coreDumpDownload: boolean;
    can: { enabled: boolean; };
    /** show the miner's name, IP and pools in the header */
    headerInfo?: boolean;
}
