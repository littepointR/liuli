#include "stm32u5xx_ll_bus.h"
#include "stm32u5xx_ll_gpio.h"
#include "stm32u5xx_ll_i2c.h"
#include "stm32u5xx_ll_rcc.h"
#include "stm32u5xx_ll_system.h"

static void i2c_pin(uint32_t pin)
{
    LL_GPIO_SetAFPin_0_7(GPIOB, pin, LL_GPIO_AF_4);
    LL_GPIO_SetPinOutputType(GPIOB, pin, LL_GPIO_OUTPUT_OPENDRAIN);
    LL_GPIO_SetPinPull(GPIOB, pin, LL_GPIO_PULL_UP);
    LL_GPIO_SetPinSpeed(GPIOB, pin, LL_GPIO_SPEED_FREQ_VERY_HIGH);
    LL_GPIO_SetPinMode(GPIOB, pin, LL_GPIO_MODE_ALTERNATE);
}

void board_init(void)
{
    LL_AHB3_GRP1_EnableClock(LL_AHB3_GRP1_PERIPH_PWR);
    LL_AHB1_GRP1_EnableClock(LL_AHB1_GRP1_PERIPH_ICACHE1);
    LL_APB3_GRP1_EnableClock(LL_APB3_GRP1_PERIPH_SYSCFG);
    LL_AHB2_GRP1_EnableClock(LL_AHB2_GRP1_PERIPH_GPIOB | LL_AHB2_GRP1_PERIPH_GPIOC);
    LL_APB1_GRP1_EnableClock(LL_APB1_GRP1_PERIPH_I2C1);

    /* Ensure HSI16 is active and selected before reconfiguring PLL1. */
    LL_RCC_HSI_Enable();
    while (!LL_RCC_HSI_IsReady()) {}
    if (LL_RCC_GetSysClkSource() != LL_RCC_SYS_CLKSOURCE_STATUS_HSI) {
        LL_RCC_SetSysClkSource(LL_RCC_SYS_CLKSOURCE_HSI);
        while (LL_RCC_GetSysClkSource() != LL_RCC_SYS_CLKSOURCE_STATUS_HSI) {}
    }

    /* Switch core supply regulator from LDO to high-efficiency SMPS (bounded on LDO-only parts). */
    PWR->CR3 |= PWR_CR3_REGSEL;
    for (unsigned t = 50000U; t && !(PWR->SVMSR & PWR_SVMSR_REGS); --t) {}

    /* Configure 16 MHz HSI16 -> PLL1 (VCO 320 MHz, SYSCLK 160 MHz) and /2 booster clock before BOOSTEN. */
    LL_RCC_PLL1_Disable();
    while (LL_RCC_PLL1_IsReady()) {}
    LL_RCC_PLL1_ConfigDomain_SYS(LL_RCC_PLL1SOURCE_HSI, 1U, 20U, 2U);
    LL_RCC_PLL1_SetVCOInputRange(LL_RCC_PLLINPUTRANGE_8_16);
    LL_RCC_PLL1_SetFRACN(0U);
    MODIFY_REG(RCC->PLL1CFGR, RCC_PLL1CFGR_PLL1MBOOST, LL_RCC_PLL1MBOOST_DIV_2);

    /* Voltage Scaling Range 1 + EPOD booster required for 160 MHz SYSCLK. */
    PWR->VOSR = (PWR->VOSR & ~PWR_VOSR_VOS) | PWR_VOSR_VOS | PWR_VOSR_BOOSTEN;
    while ((PWR->VOSR & (PWR_VOSR_VOSRDY | PWR_VOSR_BOOSTRDY)) != (PWR_VOSR_VOSRDY | PWR_VOSR_BOOSTRDY)) {}
    while (!(PWR->SVMSR & PWR_SVMSR_ACTVOSRDY)) {}

    /* Flash 4 wait states for 160 MHz in VOS Range 1. */
    LL_FLASH_SetLatency(LL_FLASH_LATENCY_4);
    while (LL_FLASH_GetLatency() != LL_FLASH_LATENCY_4) {}

    /* Configure and enable 2-way ICACHE. */
    if (ICACHE->CR & ICACHE_CR_EN) {
        ICACHE->CR &= ~ICACHE_CR_EN;
    }
    while (ICACHE->SR & ICACHE_SR_BUSYF) {}
    ICACHE->CR |= ICACHE_CR_WAYSEL;
    ICACHE->CR |= ICACHE_CR_CACHEINV;
    while (ICACHE->SR & ICACHE_SR_BUSYF) {}
    ICACHE->CR |= ICACHE_CR_EN;

    /* Lock PLL1 and switch SYSCLK to 160 MHz. */
    LL_RCC_PLL1_EnableDomain_SYS();
    LL_RCC_PLL1_Enable();
    while (!LL_RCC_PLL1_IsReady()) {}
    LL_RCC_SetSysClkSource(LL_RCC_SYS_CLKSOURCE_PLL1);
    while (LL_RCC_GetSysClkSource() != LL_RCC_SYS_CLKSOURCE_STATUS_PLL1) {}

    /* Keep I2C1 kernel clock on deterministic 16 MHz HSI16 with Fast-Mode Plus pin drive. */
    LL_RCC_SetI2CClockSource(LL_RCC_I2C1_CLKSOURCE_HSI);
    LL_SYSCFG_EnableFastModePlus(LL_SYSCFG_FASTMODEPLUS_PB6 | LL_SYSCFG_FASTMODEPLUS_PB7);
    i2c_pin(LL_GPIO_PIN_6); /* Arduino D15 / SCL */
    i2c_pin(LL_GPIO_PIN_7); /* Arduino D14 / SDA */
    LL_GPIO_SetPinPull(GPIOC, LL_GPIO_PIN_13, LL_GPIO_PULL_DOWN);
    LL_GPIO_SetPinMode(GPIOC, LL_GPIO_PIN_13, LL_GPIO_MODE_INPUT);
    SysTick_Config(160000000U / 1000U);
    NVIC_EnableIRQ(I2C1_EV_IRQn);
    NVIC_EnableIRQ(I2C1_ER_IRQn);
}

uint32_t board_button(void)
{
    return LL_GPIO_IsInputPinSet(GPIOC, LL_GPIO_PIN_13);
}

void board_wait(void) { __WFI(); }

static uint32_t bus_timing = 0x00100308U;

static void bus_init(void)
{
    LL_APB1_GRP1_ForceReset(LL_APB1_GRP1_PERIPH_I2C1);
    LL_APB1_GRP1_ReleaseReset(LL_APB1_GRP1_PERIPH_I2C1);
    /* HSI16 kernel clock: 1 MHz Fast-Mode Plus (0x00100308U) with 400 kHz fallback. */
    LL_I2C_SetTiming(I2C1, bus_timing);
    LL_I2C_Enable(I2C1);
}

/* AUTOEND generates STOP on success and on NACK. Bound all waits even if a wire is open. */
static int write_block(uint8_t address, uint8_t control, const uint8_t *bytes, unsigned count)
{
    unsigned timeout = 500000U;
    while (LL_I2C_IsActiveFlag_BUSY(I2C1))
        if (!--timeout) return 0;
    LL_I2C_HandleTransfer(I2C1, address << 1, LL_I2C_ADDRSLAVE_7BIT,
                          count + 1, LL_I2C_MODE_AUTOEND, LL_I2C_GENERATE_START_WRITE);
    unsigned sent = 0;
    timeout = 500000U;
    while (timeout--) {
        if (LL_I2C_IsActiveFlag_STOP(I2C1)) {
            int ok = !LL_I2C_IsActiveFlag_NACK(I2C1) && sent == count + 1;
            LL_I2C_ClearFlag_STOP(I2C1);
            LL_I2C_ClearFlag_NACK(I2C1);
            return ok;
        }
        if (LL_I2C_IsActiveFlag_ARLO(I2C1) || LL_I2C_IsActiveFlag_BERR(I2C1)) break;
        if (sent <= count && LL_I2C_IsActiveFlag_TXIS(I2C1)) {
            LL_I2C_TransmitData8(I2C1, sent == 0 ? control : bytes[sent - 1]);
            ++sent;
            timeout = 500000U;
        }
    }
    bus_init();
    return 0;
}

static uint8_t probe_bus(uint32_t timing, const uint8_t *init, unsigned init_len)
{
    bus_timing = timing;
    bus_init();
    for (uint8_t addr = 0x3c; addr <= 0x3d; ++addr)
        if (write_block(addr, 0x00, init, init_len)) return addr;
    return 0;
}

uint8_t oled_connect(void)
{
    static const uint8_t init[] = {
        0xae, 0xd5, 0x80, 0xa8, 0x3f, 0xd3, 0x00, 0x40,
        0x8d, 0x14, 0x20, 0x02, 0xa1, 0xc8, 0xda, 0x12,
        0x81, 0x7f, 0xd9, 0xf1, 0xdb, 0x40, 0xa4, 0xa6, 0xaf
    };
    uint8_t addr = probe_bus(0x00100308U, init, sizeof init);
    if (addr) return addr;
    return probe_bus(0x00300B15U, init, sizeof init);
}

/* Zero-copy 3-phase IRQ transfer: command[4] -> 0x40 (RELOAD) -> caller tx_ptr[data_len] (AUTOEND). */
static const uint8_t *tx_ptr;
static uint8_t command[4], address;
static volatile unsigned data_len, index_tx, phase;
static volatile int result;

static void transmit(unsigned next_phase)
{
    phase = next_phase;
    index_tx = 0;
    if (phase == 1) {
        LL_I2C_DisableIT_TC(I2C1);
        LL_I2C_HandleTransfer(I2C1, address << 1, LL_I2C_ADDRSLAVE_7BIT,
            sizeof command, LL_I2C_MODE_AUTOEND, LL_I2C_GENERATE_START_WRITE);
    } else {
        LL_I2C_EnableIT_TC(I2C1);
        LL_I2C_HandleTransfer(I2C1, address << 1, LL_I2C_ADDRSLAVE_7BIT,
            1U, LL_I2C_MODE_RELOAD, LL_I2C_GENERATE_START_WRITE);
    }
}

void oled_submit(uint8_t addr, uint8_t page, uint8_t column, const uint8_t *src, unsigned len)
{
    if (len == 0 || len > 255U) {
        result = len == 0 ? 1 : -1;
        return;
    }
    address = addr;
    command[0] = 0; command[1] = 0xb0 | page;
    command[2] = column & 15; command[3] = 0x10 | (column >> 4);
    tx_ptr = src;
    data_len = len;
    result = 0;
    LL_I2C_ClearFlag_STOP(I2C1); LL_I2C_ClearFlag_NACK(I2C1);
    LL_I2C_ClearFlag_ARLO(I2C1); LL_I2C_ClearFlag_BERR(I2C1);
    transmit(1);
    LL_I2C_EnableIT_ERR(I2C1);
    LL_I2C_EnableIT_STOP(I2C1);
    LL_I2C_EnableIT_NACK(I2C1);
    LL_I2C_EnableIT_TX(I2C1);
}

int oled_poll(void) { return result; }
void oled_abort(void) {
    NVIC_DisableIRQ(I2C1_EV_IRQn); NVIC_DisableIRQ(I2C1_ER_IRQn);
    bus_init(); phase = 0; result = -1;
    NVIC_ClearPendingIRQ(I2C1_EV_IRQn); NVIC_ClearPendingIRQ(I2C1_ER_IRQn);
    NVIC_EnableIRQ(I2C1_EV_IRQn); NVIC_EnableIRQ(I2C1_ER_IRQn);
}

static void i2c_irq(void)
{
    if (!phase) {
        LL_I2C_DisableIT_TX(I2C1); LL_I2C_DisableIT_TC(I2C1);
        LL_I2C_DisableIT_STOP(I2C1); LL_I2C_DisableIT_NACK(I2C1); LL_I2C_DisableIT_ERR(I2C1);
        LL_I2C_ClearFlag_STOP(I2C1); LL_I2C_ClearFlag_NACK(I2C1);
        LL_I2C_ClearFlag_ARLO(I2C1); LL_I2C_ClearFlag_BERR(I2C1);
        return;
    }
    if (LL_I2C_IsActiveFlag_STOP(I2C1) || LL_I2C_IsActiveFlag_NACK(I2C1)
        || LL_I2C_IsActiveFlag_ARLO(I2C1) || LL_I2C_IsActiveFlag_BERR(I2C1)) {
        unsigned expected = phase == 1 ? sizeof command : (phase == 3 ? data_len : 0U);
        int ok = LL_I2C_IsActiveFlag_STOP(I2C1) && !LL_I2C_IsActiveFlag_NACK(I2C1)
              && !LL_I2C_IsActiveFlag_ARLO(I2C1) && !LL_I2C_IsActiveFlag_BERR(I2C1)
              && expected != 0U && index_tx == expected;
        LL_I2C_ClearFlag_STOP(I2C1); LL_I2C_ClearFlag_NACK(I2C1);
        LL_I2C_ClearFlag_ARLO(I2C1); LL_I2C_ClearFlag_BERR(I2C1);
        if (ok && phase == 1) { transmit(2); return; }
        LL_I2C_DisableIT_TX(I2C1); LL_I2C_DisableIT_TC(I2C1);
        LL_I2C_DisableIT_STOP(I2C1); LL_I2C_DisableIT_NACK(I2C1); LL_I2C_DisableIT_ERR(I2C1);
        phase = 0; result = ok ? 1 : -1;
        return;
    }
    if (phase == 2 && LL_I2C_IsActiveFlag_TCR(I2C1)) {
        LL_I2C_DisableIT_TC(I2C1);
        phase = 3;
        index_tx = 0;
        LL_I2C_HandleTransfer(I2C1, address << 1, LL_I2C_ADDRSLAVE_7BIT,
            data_len, LL_I2C_MODE_AUTOEND, LL_I2C_GENERATE_NOSTARTSTOP);
    }
    if (LL_I2C_IsActiveFlag_TXIS(I2C1)) {
        if (phase == 1 && index_tx < sizeof command) {
            LL_I2C_TransmitData8(I2C1, command[index_tx++]);
        } else if (phase == 2 && index_tx == 0) {
            index_tx = 1;
            LL_I2C_TransmitData8(I2C1, 0x40U);
        } else if (phase == 3 && index_tx < data_len) {
            LL_I2C_TransmitData8(I2C1, tx_ptr[index_tx++]);
        }
    }
}

extern void DefaultHandler(void);
__attribute__((used, section(".vector_table.interrupts")))
void (*const __INTERRUPTS[LSECSSD_IRQn+1])(void) = {
    [0 ... I2C1_EV_IRQn-1] = DefaultHandler,
    [I2C1_EV_IRQn] = i2c_irq, [I2C1_ER_IRQn] = i2c_irq,
    [I2C1_ER_IRQn+1 ... LSECSSD_IRQn] = DefaultHandler
};
