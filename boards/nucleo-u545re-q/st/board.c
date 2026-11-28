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
    LL_GPIO_SetPinSpeed(GPIOB, pin, LL_GPIO_SPEED_FREQ_HIGH);
    LL_GPIO_SetPinMode(GPIOB, pin, LL_GPIO_MODE_ALTERNATE);
}

void board_init(void)
{
    LL_FLASH_SetLatency(LL_FLASH_LATENCY_1);
    while (LL_FLASH_GetLatency() != LL_FLASH_LATENCY_1) {}
    LL_RCC_HSI_Enable();
    while (!LL_RCC_HSI_IsReady()) {}
    LL_RCC_SetSysClkSource(LL_RCC_SYS_CLKSOURCE_HSI);
    while (LL_RCC_GetSysClkSource() != LL_RCC_SYS_CLKSOURCE_STATUS_HSI) {}
    LL_RCC_SetI2CClockSource(LL_RCC_I2C1_CLKSOURCE_HSI);
    LL_AHB2_GRP1_EnableClock(LL_AHB2_GRP1_PERIPH_GPIOB | LL_AHB2_GRP1_PERIPH_GPIOC);
    LL_APB1_GRP1_EnableClock(LL_APB1_GRP1_PERIPH_I2C1);
    i2c_pin(LL_GPIO_PIN_6); /* Arduino D15 / SCL */
    i2c_pin(LL_GPIO_PIN_7); /* Arduino D14 / SDA */
    LL_GPIO_SetPinPull(GPIOC, LL_GPIO_PIN_13, LL_GPIO_PULL_DOWN);
    LL_GPIO_SetPinMode(GPIOC, LL_GPIO_PIN_13, LL_GPIO_MODE_INPUT);
    SysTick_Config(16000000U / 100U);
}

uint32_t board_button(void)
{
    return LL_GPIO_IsInputPinSet(GPIOC, LL_GPIO_PIN_13);
}

void board_wait(void) { __WFI(); }

static void bus_init(void)
{
    LL_APB1_GRP1_ForceReset(LL_APB1_GRP1_PERIPH_I2C1);
    LL_APB1_GRP1_ReleaseReset(LL_APB1_GRP1_PERIPH_I2C1);
    /* HSI16, prescaler 2, 125 ns timing ticks. Standard mode, about 95 kHz. */
    LL_I2C_SetTiming(I2C1, 0x1042262AU);
    LL_I2C_Enable(I2C1);
}

/* AUTOEND generates STOP on success and on NACK. Bound all waits even if a wire is open. */
static int write_block(uint8_t address, uint8_t control, const uint8_t *bytes, unsigned count)
{
    unsigned timeout = 50000;
    while (LL_I2C_IsActiveFlag_BUSY(I2C1))
        if (!--timeout) return 0;
    LL_I2C_HandleTransfer(I2C1, address << 1, LL_I2C_ADDRSLAVE_7BIT,
                          count + 1, LL_I2C_MODE_AUTOEND, LL_I2C_GENERATE_START_WRITE);
    unsigned sent = 0;
    timeout = 50000;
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
            timeout = 50000;
        }
    }
    bus_init();
    return 0;
}

uint8_t oled_connect(void)
{
    static const uint8_t init[] = {
        0xae, 0xd5, 0x80, 0xa8, 0x3f, 0xd3, 0x00, 0x40,
        0x8d, 0x14, 0x20, 0x02, 0xa1, 0xc8, 0xda, 0x12,
        0x81, 0x7f, 0xd9, 0xf1, 0xdb, 0x40, 0xa4, 0xa6, 0xaf
    };
    bus_init();
    for (uint8_t addr = 0x3c; addr <= 0x3d; ++addr)
        if (write_block(addr, 0x00, init, sizeof init)) return addr;
    return 0;
}

int oled_page(uint8_t addr, uint8_t page, const uint8_t *row)
{
    const uint8_t position[] = { (uint8_t)(0xb0 | page), 0x00, 0x10 };
    return write_block(addr, 0x00, position, sizeof position)
        && write_block(addr, 0x40, row, 128);
}
