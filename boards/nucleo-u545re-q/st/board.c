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
    SysTick_Config(16000000U / 1000U);
    NVIC_EnableIRQ(I2C1_EV_IRQn);
    NVIC_EnableIRQ(I2C1_ER_IRQn);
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
    /* Fast mode at HSI16, 62.5 ns timing ticks, analog filter enabled. */
    LL_I2C_SetTiming(I2C1, 0x00300B15U);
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

/* IRQ owns the span until both command and data transactions end in STOP. */
static uint8_t data[129], command[4], address;
static volatile unsigned count, index_tx, phase;
static volatile int result;

static void transmit(unsigned next_phase)
{
    phase = next_phase;
    index_tx = 0;
    LL_I2C_HandleTransfer(I2C1, address << 1, LL_I2C_ADDRSLAVE_7BIT,
        phase == 1 ? sizeof command : count, LL_I2C_MODE_AUTOEND, LL_I2C_GENERATE_START_WRITE);
}

void oled_submit(uint8_t addr, uint8_t page, uint8_t column, const uint8_t *src, unsigned len)
{
    address = addr;
    command[0] = 0; command[1] = 0xb0 | page;
    command[2] = column & 15; command[3] = 0x10 | (column >> 4);
    data[0] = 0x40;
    for (unsigned i = 0; i < len; ++i) data[i+1] = src[i];
    count = len+1;
    result = 0;
    LL_I2C_EnableIT_ERR(I2C1);
    LL_I2C_EnableIT_STOP(I2C1);
    LL_I2C_EnableIT_TX(I2C1);
    transmit(1);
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
    if (!phase) return;
    unsigned size = phase == 1 ? sizeof command : count;
    if (LL_I2C_IsActiveFlag_STOP(I2C1) || LL_I2C_IsActiveFlag_ARLO(I2C1) || LL_I2C_IsActiveFlag_BERR(I2C1)) {
        int ok = LL_I2C_IsActiveFlag_STOP(I2C1) && !LL_I2C_IsActiveFlag_NACK(I2C1)
              && !LL_I2C_IsActiveFlag_ARLO(I2C1) && !LL_I2C_IsActiveFlag_BERR(I2C1) && index_tx == size;
        LL_I2C_ClearFlag_STOP(I2C1); LL_I2C_ClearFlag_NACK(I2C1);
        LL_I2C_ClearFlag_ARLO(I2C1); LL_I2C_ClearFlag_BERR(I2C1);
        if (ok && phase == 1) { transmit(2); return; }
        LL_I2C_DisableIT_TX(I2C1); LL_I2C_DisableIT_STOP(I2C1); LL_I2C_DisableIT_ERR(I2C1);
        phase = 0; result = ok ? 1 : -1;
    } else if (LL_I2C_IsActiveFlag_TXIS(I2C1) && index_tx < size) {
        uint8_t byte = phase == 1 ? command[index_tx] : data[index_tx];
        ++index_tx;
        LL_I2C_TransmitData8(I2C1, byte);
    }
}

extern void DefaultHandler(void);
__attribute__((used, section(".vector_table.interrupts")))
void (*const __INTERRUPTS[LSECSSD_IRQn+1])(void) = {
    [0 ... I2C1_EV_IRQn-1] = DefaultHandler,
    [I2C1_EV_IRQn] = i2c_irq, [I2C1_ER_IRQn] = i2c_irq,
    [I2C1_ER_IRQn+1 ... LSECSSD_IRQn] = DefaultHandler
};
