// Local synthetic proof model only. Not a production driver or policy installer.
#ifndef NEXORA_SYNTHETIC_WFP_SCOPE_H
#define NEXORA_SYNTHETIC_WFP_SCOPE_H
#include <array>
#include <cstdint>

namespace nexora_qa {
constexpr std::uint32_t exact_v4_loopback = 0x7f000001u;
constexpr std::array<std::uint8_t,16> exact_v6_loopback{
  0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1
};
constexpr bool block_v4(bool exact_test_user,std::uint32_t address) noexcept {
  return exact_test_user && address != exact_v4_loopback;
}
constexpr bool block_v6(bool exact_test_user,const std::array<std::uint8_t,16>& address) noexcept {
  return exact_test_user && address != exact_v6_loopback;
}
}
#endif
