/* 802.11k/v of the station (src/net/network.rs). C because bindgen places
 * the bit-fields after pmf_cfg in a unit of their own at offset 128, while
 * GCC (and the Wi-Fi library) packs them into byte 126: the bindgen setters
 * miss them (issue #155). */
#include "esp_wifi.h"

void wifi_sta_enable_rm_btm(wifi_config_t *c)
{
    c->sta.rm_enabled = 1;
    c->sta.btm_enabled = 1;
}
